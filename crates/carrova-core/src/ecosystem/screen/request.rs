//! The requesting side: ask a linked device to show its screen here (a
//! view) or to show this one (a push), wait for its answer, then run the
//! session on its own thread.

use std::sync::Arc;
use std::time::{Duration, Instant};

use carrova_crypto::identity::DeviceId;
use carrova_link::{
    Feature, LaneKind, LinkError, RefuseReason, ScreenAnswer, ScreenMsg, SessionKind, StopReason,
    open_lane, pick_codec, recv_screen, send_screen,
};
use carrova_transport::{Stream, TransportError};

use super::live::Live;
use super::table::{NewSession, Role, ScreenSessionId};
use super::{MAX_SIZE, ScreenEvent, capture_failed, start_capture};
use crate::cancel::Cancel;
use crate::ecosystem::supervisor::Shared;
use crate::error::{CoreError, Result};
use crate::session::Event;

/// Longest wait for the target's answer: its user has 60 s to answer.
const ANSWER_WAIT: Duration = Duration::from_secs(90);
/// How long each wait on the lane lasts before checking for a stop.
const SLICE: Duration = Duration::from_millis(50);

/// Ask `device` for a view session (`push`: show this screen there) and
/// wait for the answer; once accepted the session runs on its own thread
/// ([`ScreenEvent::Live`] … [`ScreenEvent::Ended`]).
pub(crate) fn request(
    shared: &Arc<Shared>,
    device: &DeviceId,
    push: bool,
) -> Result<ScreenSessionId> {
    if !shared.config.screen_sessions {
        // Nowhere to show the picture or the indicator.
        return Err(CoreError::ScreenUnavailable);
    }
    let (conn, generation) = shared.live(device, Some(Feature::Screen))?;
    let closed = shared
        .with_link(device, generation, |l| l.closed.clone())
        .ok_or(CoreError::NotLinked)?;
    let role = if push { Role::Sharer } else { Role::Viewer };
    let id = shared
        .screens
        .insert(NewSession {
            device: *device,
            generation,
            role,
            kind: SessionKind::View,
            target: false,
            push,
        })
        .ok_or(CoreError::ScreenBusy)?;
    shared.emit(Event::ScreenSession(ScreenEvent::Requested {
        id,
        device: *device,
        push,
    }));
    let asking = Asking {
        shared,
        id,
        device: *device,
        generation,
        push,
        closed,
    };
    let live = asking.ask(&conn).and_then(|live| {
        let shared = Arc::clone(shared);
        shared.spawn("carrova-screen", move || live.run())
    });
    if let Err(e) = live {
        shared.screens.remove(id);
        return Err(e);
    }
    Ok(id)
}

/// A request on its way.
struct Asking<'a> {
    shared: &'a Arc<Shared>,
    id: ScreenSessionId,
    device: DeviceId,
    generation: u64,
    push: bool,
    closed: Cancel,
}

impl Asking<'_> {
    /// Open the lane, send the request and take the answer: the session to
    /// run once accepted.
    fn ask(&self, conn: &carrova_transport::Connection) -> Result<Live> {
        let mut stream = match open_lane(conn, LaneKind::Screen) {
            Err(LinkError::Refused(RefuseReason::Unknown)) => {
                self.shared.with_link(&self.device, self.generation, |l| {
                    l.screen_supported = Some(false);
                });
                return Err(CoreError::PeerTooOld);
            }
            // A device that serves no screen sessions (headless) or has
            // them off by now.
            Err(LinkError::Refused(_)) => return Err(CoreError::ScreenUnavailable),
            opened => opened?,
        };
        let (codecs, max_size) = if self.push {
            (Vec::new(), None)
        } else {
            (self.shared.decoders(), Some(MAX_SIZE))
        };
        let request = ScreenMsg::Request {
            kind: SessionKind::View,
            push: self.push,
            codecs,
            max_size,
        };
        send_screen(&mut stream, &request)?;
        let accepted = match self.answer(&mut stream)? {
            ScreenAnswer::Accept {
                session,
                codec,
                codecs,
                max_size,
            } => (session, codec, codecs, max_size),
            ScreenAnswer::Decline => return Err(LinkError::Declined.into()),
            ScreenAnswer::Expired => return Err(LinkError::Expired.into()),
            ScreenAnswer::Busy => return Err(CoreError::ScreenBusy),
            ScreenAnswer::Unsupported | ScreenAnswer::NeedsSetup => {
                return Err(CoreError::ScreenUnavailable);
            }
        };
        let (session, codec, codecs, max_size) = accepted;
        self.shared.screens.approved(self.id, session);
        let (codec, capture) = if self.push {
            let encoders = self.shared.platform().screen_encoders();
            let Some(codec) = pick_codec(&encoders, &codecs) else {
                return Err(stop(
                    &mut stream,
                    StopReason::Unsupported,
                    CoreError::ScreenUnavailable,
                ));
            };
            match start_capture(self.shared, &self.device, codec, max_size) {
                Ok(capture) => (codec, Some(capture)),
                Err(e) => return Err(stop(&mut stream, capture_failed(&e), e.into())),
            }
        } else {
            match codec.filter(|c| self.shared.decoders().contains(c)) {
                Some(codec) => (codec, None),
                None => {
                    let e = LinkError::Protocol("screen answer without a codec this side decodes");
                    return Err(stop(&mut stream, StopReason::Protocol, e.into()));
                }
            }
        };
        Ok(Live {
            shared: Arc::clone(self.shared),
            id: self.id,
            device: self.device,
            generation: self.generation,
            session,
            role: if self.push {
                Role::Sharer
            } else {
                Role::Viewer
            },
            codec,
            closed: self.closed.clone(),
            stream,
            capture,
        })
    }

    /// The target's answer; [`CoreError::Cancelled`] if this side stopped
    /// the request first (the target is told).
    fn answer(&self, stream: &mut Stream) -> Result<ScreenAnswer> {
        let until = Instant::now() + ANSWER_WAIT;
        loop {
            if let Some(reason) = self.shared.screens.stopping(self.id) {
                return Err(stop(stream, reason, CoreError::Cancelled));
            }
            if self.closed.is_cancelled() {
                return Err(CoreError::NotLinked);
            }
            if Instant::now() >= until {
                return Err(LinkError::Expired.into());
            }
            match recv_screen(stream, SLICE) {
                Ok(ScreenMsg::Answer(answer)) => return Ok(answer),
                Ok(ScreenMsg::Stop { .. }) => {
                    return Err(
                        LinkError::Protocol("screen session stopped before its answer").into(),
                    );
                }
                Ok(_) | Err(LinkError::Transport(TransportError::Timeout)) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}

/// Tell the peer the session ends for `reason` (best effort) and return
/// `error`.
fn stop(stream: &mut Stream, reason: StopReason, error: CoreError) -> CoreError {
    let _ = send_screen(stream, &ScreenMsg::Stop { reason });
    error
}
