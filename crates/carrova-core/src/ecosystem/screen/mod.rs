//! Screen sessions (ADR 0005): the user's screen settings, the sessions
//! this device runs (requested here or asked of it) and their events.
//!
//! Never logs frames, session ids or anything on screen.

mod live;
mod request;
mod serve;
mod settings;
mod table;

use carrova_crypto::identity::DeviceId;
use carrova_link::{PauseReason, StopReason};
use carrova_platform::{CaptureRequest, Codec, PlatformError, ScreenCapture, Size};
use serde::{Deserialize, Serialize};

pub(crate) use request::request;
pub(crate) use serve::serve;
pub use settings::{ScreenSettings, WhoCanAsk};
pub(crate) use settings::{load, save};
pub(crate) use table::Sessions;
pub use table::{Role, ScreenSessionId, ScreenSessionView};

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
        /// with the video.
        size: Option<Size>,
    },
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

/// Codecs this device's viewer decodes, most preferred first.
// shortcut: the webview's VP8 baseline (spike S2); upgrade to what the
// front-end reports (`VideoDecoder.isConfigSupported`) once it reports it.
const DECODERS: [Codec; 1] = [Codec::Vp8];

/// The largest picture a viewer asks for (long edge ≤ 1920 px).
const MAX_SIZE: Size = Size { w: 1920, h: 1080 };

/// Start capturing this screen in `codec`, at most `max_size` (the OS may
/// ask its user first).
fn start_capture(
    shared: &Shared,
    codec: Codec,
    max_size: Option<Size>,
) -> Result<Box<dyn ScreenCapture>, PlatformError> {
    shared.platform().start_screen_capture(&CaptureRequest {
        max_size: max_size.unwrap_or(MAX_SIZE),
        codecs: vec![codec],
        restore_token: None,
    })
}

/// What a failed capture start ends the session with.
fn capture_failed(e: &PlatformError) -> StopReason {
    match e {
        PlatformError::Denied => StopReason::OsDenied,
        PlatformError::Ended => StopReason::OsEnded,
        _ => StopReason::Unsupported,
    }
}
