//! Screen sessions (ADR 0005): the user's screen settings, the sessions
//! this device runs (requested here or asked of it) and their events.
//!
//! Never logs frames, session ids or anything on screen.

mod frames;
mod live;
mod lock;
mod rate;
mod request;
mod serve;
mod settings;
mod table;
mod token;

use carrova_crypto::identity::DeviceId;
use carrova_link::{PauseReason, StopReason};
use carrova_platform::{CaptureRequest, Codec, PlatformError, ScreenCapture, Size};
use serde::{Deserialize, Serialize};

pub(crate) use frames::receive;
pub use frames::{FrameOutcome, FrameSink, NoFrames};
pub(crate) use request::request;
pub(crate) use serve::serve;
pub use settings::{ScreenSettings, WhoCanAsk};
pub(crate) use settings::{load, save};
pub(crate) use table::Sessions;
pub use table::{Role, ScreenSessionId, ScreenSessionView};
pub(crate) use token::clear_unless as clear_token_unless;

use super::supervisor::Shared;

/// What a screen session went through ([`crate::Event::ScreenSession`]).
/// Never carries frames or the wire's session id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScreenEvent {
    /// This device asked `device` for a session (it is waiting for the
    /// answer; [`super::Supervisor::stop_screen`] withdraws it).
    Requested {
        id: ScreenSessionId,
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        device: DeviceId,
        /// This device shares its own screen.
        push: bool,
    },
    /// The session runs. With `role` [`Role::Sharer`] this screen is seen:
    /// front-ends must show the indicator until [`Self::Ended`].
    Live {
        id: ScreenSessionId,
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        device: DeviceId,
        role: Role,
        codec: Codec,
        /// The captured picture's size (sharer); the viewer learns it
        /// from [`Self::Resized`].
        size: Option<Size>,
    },
    /// The viewer's picture has `size` from now on (sent before the first
    /// frame and on every change, e.g. a rotated phone).
    Resized { id: ScreenSessionId, size: Size },
    /// The sharer stopped sending frames for a while.
    Paused {
        id: ScreenSessionId,
        reason: PauseReason,
    },
    /// Frames flow again.
    Resumed { id: ScreenSessionId },
    /// The picture's quality is lowered (`slow`) or back to normal.
    Quality { id: ScreenSessionId, slow: bool },
    /// The session ended after `seconds` live.
    Ended {
        id: ScreenSessionId,
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        device: DeviceId,
        role: Role,
        seconds: u32,
        reason: StopReason,
    },
}

/// Codecs a viewer decodes until its front-end says
/// ([`super::Supervisor::set_decodable_codecs`]): the webview's VP8
/// baseline (spike S2).
pub(super) const DEFAULT_DECODERS: [Codec; 1] = [Codec::Vp8];

/// The largest picture a viewer asks for (long edge ≤ 1920 px).
const MAX_SIZE: Size = Size { w: 1920, h: 1080 };

/// The longest edge captured, whatever the peer asks for.
const MAX_EDGE: u32 = 1920;

/// Start capturing this screen for `device` in `codec`, at most
/// `max_size` (the OS may ask its user first, unless the saved portal
/// token lets it skip that). A new token is kept while some device may
/// always view this screen.
fn start_capture(
    shared: &Shared,
    device: &DeviceId,
    codec: Codec,
    max_size: Option<Size>,
) -> Result<Box<dyn ScreenCapture>, PlatformError> {
    // Named on the OS surface showing the share (Android's notification).
    let peer = (shared.peers().iter())
        .find(|p| p.id() == *device)
        .map(|p| p.record.name.clone())
        .unwrap_or_default();
    let platform = &**shared.platform();
    let restore_token = token::load(platform);
    let capture = platform.start_screen_capture(&CaptureRequest {
        // The peer's size is untrusted: cap each edge (portrait stays portrait).
        max_size: max_size.map_or(MAX_SIZE, |s| Size {
            w: s.w.clamp(1, MAX_EDGE),
            h: s.h.clamp(1, MAX_EDGE),
        }),
        codecs: vec![codec],
        restore_token: restore_token.clone(),
        peer,
    })?;
    if let Some(new) = capture.restore_token()
        && Some(&new) != restore_token.as_ref()
        && shared.screen_always()
        && let Err(e) = token::save(platform, &new)
    {
        tracing::warn!(error = %e, "could not save the portal token");
    }
    Ok(capture)
}

/// What a failed capture start ends the session with.
fn capture_failed(e: &PlatformError) -> StopReason {
    match e {
        PlatformError::Denied => StopReason::OsDenied,
        PlatformError::Ended => StopReason::OsEnded,
        // Stop on the OS surface (Android's notification) is the in-app Stop.
        PlatformError::Stopped => StopReason::User,
        _ => StopReason::Unsupported,
    }
}
