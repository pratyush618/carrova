//! Screen capture on Linux: the ScreenCast portal + PipeWire on Wayland,
//! MIT-SHM `GetImage` on X11. Both hand raw frames to one encode path:
//! paced to the target frame rate, unchanged frames skipped (BLAKE3 of
//! the pixels, in memory only) except a 1 fps keep-alive, scaled to fit,
//! then VP8.

use std::ffi::OsStr;
use std::time::{Duration, Instant};

use super::LinuxEnv;
use crate::media::convert::{fit, to_i420};
use crate::media::vp8::Vp8Encoder;
use crate::{
    CaptureRequest, CaptureTarget, Codec, EncodedFrame, PlatformError, RawFrame, ScreenCapture,
    Size, VideoConfig,
};

mod portal;
mod x11;

/// What a share starts with until rate control says otherwise (spec:
/// 4 Mbit/s, 30 fps, full size).
const START: CaptureTarget = CaptureTarget {
    bitrate_kbps: 4000,
    fps: 30,
    scale_pct: 100,
};
/// An unchanged screen still sends a frame this often.
const KEEPALIVE: Duration = Duration::from_secs(1);

/// Which display server the session captures from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Backend {
    /// ScreenCast portal + PipeWire.
    Wayland,
    /// The X server's root window.
    X11,
}

/// The backend for a session: `XDG_SESSION_TYPE` decides when it names
/// one, else a set `WAYLAND_DISPLAY` means Wayland.
pub(super) fn pick_backend(
    session_type: Option<&OsStr>,
    wayland_display: Option<&OsStr>,
) -> Backend {
    match session_type.and_then(OsStr::to_str) {
        Some("wayland") => Backend::Wayland,
        Some("x11") => Backend::X11,
        _ if wayland_display.is_some_and(|d| !d.is_empty()) => Backend::Wayland,
        _ => Backend::X11,
    }
}

/// Starts capturing as `req` asks, from the session's display server.
pub(super) fn start(
    env: &LinuxEnv,
    req: &CaptureRequest,
) -> Result<Box<dyn ScreenCapture>, PlatformError> {
    if !req.codecs.contains(&Codec::Vp8) {
        return Err(PlatformError::Unsupported("screen codec other than VP8"));
    }
    let source: Box<dyn Source> = match pick_backend(
        env.xdg_session_type.as_deref(),
        env.wayland_display.as_deref(),
    ) {
        Backend::Wayland => Box::new(portal::PortalSource::start(req)?),
        Backend::X11 => Box::new(x11::X11Source::connect()?),
    };
    Ok(Box::new(LinuxCapture::new(source, req.max_size)))
}

/// Where raw frames come from.
trait Source: Send {
    /// The newest frame captured since the last call, waiting until
    /// `deadline` for one; `Ok(None)` when none came.
    fn next(&mut self, deadline: Instant) -> Result<Option<RawFrame<'_>>, PlatformError>;

    /// The screen's size as far as known now (before any frame).
    fn size(&self) -> Size;

    /// The portal's restore token, if it issued one.
    fn restore_token(&self) -> Option<String> {
        None
    }
}

/// A running capture: a [`Source`] plus the shared encode path.
struct LinuxCapture {
    source: Box<dyn Source>,
    encode: Encode,
    keep: KeepAlive,
    /// When the last frame was taken from the source (pacing).
    last: Option<Instant>,
}

impl LinuxCapture {
    fn new(source: Box<dyn Source>, max_size: Size) -> Self {
        let out = out_size(source.size(), max_size, START.scale_pct);
        Self {
            source,
            encode: Encode {
                max_size,
                target: START,
                out,
                encoder: None,
                force_key: true,
                i420: Vec::new(),
                started: Instant::now(),
            },
            keep: KeepAlive::default(),
            last: None,
        }
    }
}

impl ScreenCapture for LinuxCapture {
    fn config(&self) -> VideoConfig {
        VideoConfig {
            codec: Codec::Vp8,
            size: self.encode.out,
            description: None,
        }
    }

    fn next_frame(&mut self, wait: Duration) -> Result<Option<EncodedFrame>, PlatformError> {
        let deadline = Instant::now() + wait;
        loop {
            if let Some(last) = self.last {
                let due = last + Duration::from_secs(1) / u32::from(self.encode.target.fps.max(1));
                if due > deadline {
                    sleep_until(deadline);
                    return Ok(None);
                }
                sleep_until(due);
            }
            let Some(frame) = self.source.next(deadline)? else {
                return Ok(None);
            };
            let now = Instant::now();
            self.last = Some(now);
            let hash = blake3::hash(frame.data);
            if self.keep.admit(hash, now, self.encode.force_key)
                && let Some(encoded) = self.encode.frame(&frame)?
            {
                return Ok(Some(encoded));
            }
        }
    }

    fn set_target(&mut self, target: CaptureTarget) {
        self.encode.target = target;
        if let Some(encoder) = &mut self.encode.encoder {
            encoder.set_target(target);
        }
    }

    fn keyframe(&mut self) {
        self.encode.force_key = true;
    }

    fn restore_token(&self) -> Option<String> {
        self.source.restore_token()
    }
}

impl std::fmt::Debug for LinuxCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinuxCapture")
            .field("out", &self.encode.out)
            .field("target", &self.encode.target)
            .finish_non_exhaustive()
    }
}

/// Raw frame → I420 → VP8, rebuilding the encoder when the size changes.
struct Encode {
    max_size: Size,
    target: CaptureTarget,
    /// Size of the frames encoded now ([`ScreenCapture::config`]).
    out: Size,
    /// Encoder for `out`; `None` until the first frame.
    encoder: Option<Vp8Encoder>,
    force_key: bool,
    i420: Vec<u8>,
    started: Instant,
}

impl Encode {
    fn frame(&mut self, raw: &RawFrame<'_>) -> Result<Option<EncodedFrame>, PlatformError> {
        let wanted = out_size(raw.size, self.max_size, self.target.scale_pct);
        let size = to_i420(raw, wanted, &mut self.i420)?;
        let encoder = match &mut self.encoder {
            Some(encoder) if size == self.out => encoder,
            slot => {
                // A new size: new encoder, its first frame a key.
                self.out = size;
                self.force_key = true;
                slot.insert(Vp8Encoder::new(size, self.target)?)
            }
        };
        let pts_us = u64::try_from(self.started.elapsed().as_micros()).unwrap_or(u64::MAX);
        let frame = encoder.encode(&self.i420, pts_us, self.force_key)?;
        if frame.is_some() {
            self.force_key = false;
        }
        Ok(frame)
    }
}

/// Lets a frame through when the screen changed, a key is due, or the
/// last one sent is [`KEEPALIVE`] old.
#[derive(Debug, Default)]
struct KeepAlive {
    last_hash: Option<blake3::Hash>,
    last_sent: Option<Instant>,
}

impl KeepAlive {
    fn admit(&mut self, hash: blake3::Hash, now: Instant, force: bool) -> bool {
        let changed = self.last_hash != Some(hash);
        let stale = self
            .last_sent
            .is_none_or(|sent| now.duration_since(sent) >= KEEPALIVE);
        if !(changed || stale || force) {
            return false;
        }
        self.last_hash = Some(hash);
        self.last_sent = Some(now);
        true
    }
}

/// The encoded size for a `src` screen: fitted inside `max` (aspect kept,
/// never enlarged), scaled by `scale_pct`, long edge ≤ 1920, even. A 4K
/// screen into 1080p lands on exactly half, the converter's fast path.
fn out_size(src: Size, max: Size, scale_pct: u8) -> Size {
    let (sw, sh) = (u64::from(src.w.max(1)), u64::from(src.h.max(1)));
    let (mw, mh) = (u64::from(max.w), u64::from(max.h));
    let (w, h) = if sw <= mw && sh <= mh {
        (sw, sh)
    } else if sw * mh >= mw * sh {
        (mw, sh * mw / sw)
    } else {
        (sw * mh / sh, mh)
    };
    let pct = u64::from(scale_pct.clamp(1, 100));
    let scaled = |v: u64| u32::try_from(v * pct / 100).unwrap_or(u32::MAX);
    fit(Size {
        w: scaled(w),
        h: scaled(h),
    })
}

fn sleep_until(at: Instant) {
    let now = Instant::now();
    if at > now {
        std::thread::sleep(at - now);
    }
}

#[cfg(test)]
#[path = "../../../tests/linux/capture/unit.rs"]
mod tests;
