//! Wayland capture: the ScreenCast portal picks the monitor, its PipeWire
//! stream delivers the frames. Two threads per share: one stays inside
//! the portal session (zbus runs there) until we stop or the portal
//! closes it, one runs the PipeWire loop and keeps only the newest frame.

use std::io::Cursor;
use std::os::fd::OwnedFd;
use std::pin::pin;
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
    StartCastOptions,
};
use ashpd::desktop::{CreateSessionOptions, PersistMode, ResponseError, Session};
use futures_channel::oneshot;
use futures_util::StreamExt as _;
use futures_util::future::{Either, select};
use pipewire as pw;
use pw::spa::buffer::ChunkFlags;
use pw::spa::param::ParamType;
use pw::spa::param::format::{FormatProperties, MediaSubtype, MediaType};
use pw::spa::param::video::{VideoFormat, VideoInfoRaw};
use pw::spa::pod::serialize::PodSerializer;
use pw::spa::pod::{Pod, Value};
use pw::spa::utils::{Direction, Fraction, Rectangle, SpaTypes};
use pw::stream::{StreamFlags, StreamState};

use crate::{CaptureRequest, PixelFormat, PlatformError, RawFrame, Size};

use super::Source;

/// What portal failures are reported against.
const PORTAL: &str = "ScreenCast portal";
/// What PipeWire failures are reported against.
const PIPEWIRE: &str = "PipeWire screen stream";
/// Largest source accepted when the compositor cannot scale for us.
const MAX_SOURCE: u32 = 16_384;

/// A user's refusal is [`PlatformError::Denied`]; anything else is I/O.
pub(super) fn portal_error(e: ashpd::Error) -> PlatformError {
    match e {
        ashpd::Error::Response(ResponseError::Cancelled) => PlatformError::Denied,
        e => io_error(PORTAL, e),
    }
}

fn io_error(what: &str, e: impl std::fmt::Display) -> PlatformError {
    PlatformError::io(what, std::io::Error::other(e.to_string()))
}

/// One frame copied out of a PipeWire buffer (no `Debug`: pixels).
pub(super) struct Frame {
    pub(super) size: Size,
    pub(super) stride: u32,
    pub(super) format: PixelFormat,
    pub(super) data: Vec<u8>,
}

/// The newest frame, handed from the PipeWire thread to the capture.
#[derive(Default)]
pub(super) struct Slot {
    state: Mutex<SlotState>,
    ready: Condvar,
}

#[derive(Default)]
struct SlotState {
    frame: Option<Frame>,
    /// A taken frame's buffer, reused for the next copy.
    spare: Option<Vec<u8>>,
    ended: bool,
}

impl Slot {
    fn state(&self) -> MutexGuard<'_, SlotState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces any untaken frame with a copy of `data`.
    pub(super) fn put(&self, size: Size, stride: u32, format: PixelFormat, data: &[u8]) {
        let mut s = self.state();
        let mut buf = s
            .frame
            .take()
            .map(|f| f.data)
            .or_else(|| s.spare.take())
            .unwrap_or_default();
        buf.clear();
        buf.extend_from_slice(data);
        s.frame = Some(Frame {
            size,
            stride,
            format,
            data: buf,
        });
        self.ready.notify_all();
    }

    /// The share is over: takers get [`PlatformError::Ended`].
    pub(super) fn end(&self) {
        self.state().ended = true;
        self.ready.notify_all();
    }

    /// The newest untaken frame, waiting until `deadline`.
    pub(super) fn take(&self, deadline: Instant) -> Result<Option<Frame>, PlatformError> {
        let mut s = self.state();
        loop {
            if let Some(frame) = s.frame.take() {
                return Ok(Some(frame));
            }
            if s.ended {
                return Err(PlatformError::Ended);
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(None);
            }
            s = self
                .ready
                .wait_timeout(s, deadline - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Gives a taken frame's buffer back for reuse.
    fn recycle(&self, data: Vec<u8>) {
        self.state().spare = Some(data);
    }
}

/// A running portal share.
pub(super) struct PortalSource {
    slot: Arc<Slot>,
    /// The frame lent out by the last [`Source::next`].
    frame: Option<Frame>,
    size: Size,
    token: Option<String>,
    pipewire: Option<(pw::channel::Sender<()>, JoinHandle<()>)>,
    portal: Option<(oneshot::Sender<()>, JoinHandle<()>)>,
}

impl std::fmt::Debug for PortalSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PortalSource")
            .field("size", &self.size)
            .field("token", &self.token.as_ref().map(|_| ".."))
            .finish_non_exhaustive()
    }
}

/// What the portal handed over for the chosen monitor.
struct Opened {
    node: u32,
    size: Option<Size>,
    fd: OwnedFd,
    token: Option<String>,
}

impl PortalSource {
    /// Asks the portal for a monitor (the user picks, unless `req`'s
    /// restore token still holds) and starts its PipeWire stream.
    pub(super) fn start(req: &CaptureRequest) -> Result<Self, PlatformError> {
        let slot = Arc::new(Slot::default());
        let (setup_tx, setup_rx) = mpsc::sync_channel(1);
        let (stop_tx, stop_rx) = oneshot::channel();
        let token = req.restore_token.clone();
        let portal = thread::Builder::new()
            .name("carrova-portal".into())
            .spawn({
                let slot = Arc::clone(&slot);
                move || ashpd::zbus::block_on(run_portal(token, &setup_tx, stop_rx, &slot))
            })
            .map_err(|e| PlatformError::io(PORTAL, e))?;
        let opened = match setup_rx.recv() {
            Ok(Ok(opened)) => opened,
            failed => {
                let _ = portal.join();
                return Err(match failed {
                    Ok(Err(e)) => e,
                    _ => io_error(PORTAL, "portal thread ended"),
                });
            }
        };
        let size = opened.size.unwrap_or(req.max_size);
        // From here on, dropping `source` closes the portal session.
        let mut source = Self {
            slot,
            frame: None,
            size,
            token: opened.token,
            pipewire: None,
            portal: Some((stop_tx, portal)),
        };
        // Ask the compositor to scale to what we send (where it can).
        let want = super::out_size(size, req.max_size, 100);
        source.pipewire = Some(spawn_stream(
            opened.fd,
            opened.node,
            want,
            Arc::clone(&source.slot),
        )?);
        Ok(source)
    }
}

impl Source for PortalSource {
    fn next(&mut self, deadline: Instant) -> Result<Option<RawFrame<'_>>, PlatformError> {
        if let Some(old) = self.frame.take() {
            self.slot.recycle(old.data);
        }
        let Some(frame) = self.slot.take(deadline)? else {
            return Ok(None);
        };
        let f = self.frame.insert(frame);
        Ok(Some(RawFrame {
            size: f.size,
            stride: f.stride,
            format: f.format,
            data: &f.data,
        }))
    }

    fn size(&self) -> Size {
        self.size
    }

    fn restore_token(&self) -> Option<String> {
        self.token.clone()
    }
}

impl Drop for PortalSource {
    fn drop(&mut self) {
        if let Some((stop, thread)) = self.pipewire.take() {
            let _ = stop.send(());
            let _ = thread.join();
        }
        if let Some((stop, thread)) = self.portal.take() {
            let _ = stop.send(());
            let _ = thread.join();
        }
    }
}

/// The portal thread: open a session, report the stream, then hold the
/// session until `stop` fires or the portal closes it, and close it.
async fn run_portal(
    token: Option<String>,
    setup: &SyncSender<Result<Opened, PlatformError>>,
    stop: oneshot::Receiver<()>,
    slot: &Slot,
) {
    let opened = async {
        let proxy = Screencast::new().await?;
        let session = proxy
            .create_session(CreateSessionOptions::default())
            .await?;
        Ok::<_, ashpd::Error>((proxy, session))
    }
    .await;
    let (proxy, session) = match opened {
        Ok(opened) => opened,
        Err(e) => {
            let _ = setup.send(Err(portal_error(e)));
            return;
        }
    };
    match cast(&proxy, &session, token.as_deref()).await {
        Ok(opened) => {
            if setup.send(Ok(opened)).is_ok() {
                wait_for_end(&session, stop, slot).await;
            }
        }
        Err(e) => {
            let _ = setup.send(Err(portal_error(e)));
        }
    }
    let _ = session.close().await;
}

/// Select one monitor (cursor drawn in), start, open the PipeWire remote.
async fn cast(
    proxy: &Screencast,
    session: &Session<Screencast>,
    token: Option<&str>,
) -> Result<Opened, ashpd::Error> {
    let mut options = SelectSourcesOptions::default()
        .set_sources(SourceType::MONITOR)
        .set_cursor_mode(CursorMode::EMBEDDED)
        .set_multiple(false);
    // Persistence needs ScreenCast v4 (GNOME 46 has 5).
    if proxy.version() >= 4 {
        let persist = if token.is_some() {
            PersistMode::ExplicitlyRevoked
        } else {
            PersistMode::Application
        };
        options = options.set_persist_mode(persist).set_restore_token(token);
    }
    proxy.select_sources(session, options).await?.response()?;
    let streams = proxy
        .start(session, None, StartCastOptions::default())
        .await?
        .response()?;
    let stream = streams.streams().first().ok_or(ashpd::Error::NoResponse)?;
    let fd = proxy
        .open_pipe_wire_remote(session, OpenPipeWireRemoteOptions::default())
        .await?;
    let size = stream.size().and_then(|(w, h)| {
        Some(Size {
            w: u32::try_from(w).ok()?,
            h: u32::try_from(h).ok()?,
        })
    });
    Ok(Opened {
        node: stream.pipe_wire_node_id(),
        size,
        fd,
        token: streams.restore_token().map(str::to_owned),
    })
}

/// Waits for our stop or the portal's `Closed` (e.g. GNOME's Stop
/// button); the latter ends the share.
async fn wait_for_end(session: &Session<Screencast>, stop: oneshot::Receiver<()>, slot: &Slot) {
    let closed = async {
        match session.receive_closed().await {
            Ok(closed) => {
                pin!(closed).next().await;
            }
            // No signal to wait for: only our stop ends it.
            Err(_) => std::future::pending::<()>().await,
        }
    };
    if let Either::Right(_) = select(stop, pin!(closed)).await {
        slot.end();
    }
}

/// Starts the PipeWire thread on the portal's remote `fd`, streaming
/// `node` into `slot`; returns once the stream is connected.
fn spawn_stream(
    fd: OwnedFd,
    node: u32,
    want: Size,
    slot: Arc<Slot>,
) -> Result<(pw::channel::Sender<()>, JoinHandle<()>), PlatformError> {
    let (stop_tx, stop_rx) = pw::channel::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let thread = thread::Builder::new()
        .name("carrova-pipewire".into())
        .spawn(move || {
            if let Err(e) = run_stream(fd, node, want, &slot, stop_rx, &ready_tx) {
                slot.end();
                let _ = ready_tx.send(Err(e));
            }
        })
        .map_err(|e| PlatformError::io(PIPEWIRE, e))?;
    match ready_rx.recv() {
        Ok(Ok(())) => Ok((stop_tx, thread)),
        failed => {
            let _ = stop_tx.send(());
            let _ = thread.join();
            Err(match failed {
                Ok(Err(e)) => e,
                _ => io_error(PIPEWIRE, "stream thread ended"),
            })
        }
    }
}

/// The PipeWire loop of one share; returns when stopped.
fn run_stream(
    fd: OwnedFd,
    node: u32,
    want: Size,
    slot: &Arc<Slot>,
    stop: pw::channel::Receiver<()>,
    ready: &SyncSender<Result<(), PlatformError>>,
) -> Result<(), PlatformError> {
    let pw_err = |e: pw::Error| io_error(PIPEWIRE, e);
    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None).map_err(pw_err)?;
    let context = pw::context::ContextRc::new(&mainloop, None).map_err(pw_err)?;
    let core = context.connect_fd_rc(fd, None).map_err(pw_err)?;
    let stream = pw::stream::StreamBox::new(
        &core,
        "carrova-screen",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )
    .map_err(pw_err)?;
    let _listener = stream
        .add_local_listener_with_user_data(None::<(Size, PixelFormat)>)
        .state_changed({
            let slot = Arc::clone(slot);
            move |_, _, _, new| {
                // The node went away (portal closed, monitor gone).
                if matches!(new, StreamState::Error(_) | StreamState::Unconnected) {
                    slot.end();
                }
            }
        })
        .param_changed(|_, negotiated, id, param| {
            let Some(param) = param else { return };
            if id != ParamType::Format.as_raw() {
                return;
            }
            let mut info = VideoInfoRaw::new();
            *negotiated = info.parse(param).ok().and_then(|_| {
                let size = Size {
                    w: info.size().width,
                    h: info.size().height,
                };
                pixel_format(info.format()).map(|format| (size, format))
            });
        })
        .process({
            let slot = Arc::clone(slot);
            move |stream, negotiated| {
                if let Some((size, format)) = *negotiated {
                    copy_newest(stream, size, format, &slot);
                }
            }
        })
        .register()
        .map_err(pw_err)?;

    let preferred = format_pod(want)?;
    let any = format_pod(Size {
        w: MAX_SOURCE,
        h: MAX_SOURCE,
    })?;
    let bad_pod = || io_error(PIPEWIRE, "format pod");
    // The compositor takes the first it can meet: our size if it scales,
    // else the monitor's own.
    let mut params = [
        Pod::from_bytes(&preferred).ok_or_else(bad_pod)?,
        Pod::from_bytes(&any).ok_or_else(bad_pod)?,
    ];
    stream
        .connect(
            Direction::Input,
            Some(node),
            StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(pw_err)?;
    let _stop = stop.attach(mainloop.loop_(), {
        let mainloop = mainloop.clone();
        move |()| mainloop.quit()
    });
    let _ = ready.send(Ok(()));
    mainloop.run();
    Ok(())
}

/// Copies the newest queued buffer (older ones are skipped) into `slot`.
fn copy_newest(stream: &pw::stream::Stream, size: Size, format: PixelFormat, slot: &Slot) {
    let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
    };
    while let Some(newer) = stream.dequeue_buffer() {
        buffer = newer;
    }
    let Some(data) = buffer.datas_mut().first_mut() else {
        return;
    };
    let chunk = data.chunk();
    let (offset, len, stride) = (
        chunk.offset() as usize,
        chunk.size() as usize,
        chunk.stride(),
    );
    // Empty chunks carry only cursor or damage updates.
    if len == 0 || chunk.flags().contains(ChunkFlags::CORRUPTED) {
        return;
    }
    let stride = u32::try_from(stride)
        .ok()
        .filter(|&s| s > 0)
        .unwrap_or(size.w * 4);
    let need = u64::from(stride) * u64::from(size.h.saturating_sub(1)) + u64::from(size.w) * 4;
    // A DMA-BUF is not mapped (`None`): we never offer modifiers, so the
    // compositor sends shared memory.
    let Some(bytes) = data.data().and_then(|d| d.get(offset..offset + len)) else {
        return;
    };
    if (bytes.len() as u64) >= need {
        slot.put(size, stride, format, bytes);
    }
}

/// Our pixel layout for a negotiated PipeWire format (alpha ignored).
pub(super) fn pixel_format(format: VideoFormat) -> Option<PixelFormat> {
    match format {
        VideoFormat::BGRx | VideoFormat::BGRA => Some(PixelFormat::Bgrx),
        VideoFormat::RGBx | VideoFormat::RGBA => Some(PixelFormat::Rgbx),
        _ => None,
    }
}

/// An `EnumFormat` for raw 4-byte video up to `max` (default `max`).
fn format_pod(max: Size) -> Result<Vec<u8>, PlatformError> {
    let rect = Rectangle {
        width: max.w,
        height: max.h,
    };
    let object = pw::spa::pod::object!(
        SpaTypes::ObjectParamFormat,
        ParamType::EnumFormat,
        pw::spa::pod::property!(FormatProperties::MediaType, Id, MediaType::Video),
        pw::spa::pod::property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        pw::spa::pod::property!(
            FormatProperties::VideoFormat,
            Choice,
            Enum,
            Id,
            VideoFormat::BGRx,
            VideoFormat::BGRx,
            VideoFormat::BGRA,
            VideoFormat::RGBx,
            VideoFormat::RGBA
        ),
        pw::spa::pod::property!(
            FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            rect,
            Rectangle {
                width: 1,
                height: 1
            },
            rect
        ),
        pw::spa::pod::property!(
            FormatProperties::VideoFramerate,
            Choice,
            Range,
            Fraction,
            Fraction { num: 30, denom: 1 },
            Fraction { num: 0, denom: 1 },
            Fraction {
                num: 1000,
                denom: 1
            }
        ),
    );
    PodSerializer::serialize(Cursor::new(Vec::new()), &Value::Object(object))
        .map(|(cursor, _)| cursor.into_inner())
        .map_err(|e| io_error(PIPEWIRE, format!("{e:?}")))
}
