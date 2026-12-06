//! Screen capture: what a share asks the OS for and the running capture it
//! gets back (encoded frames, newest first, never a backlog).

use std::fmt;
use std::time::Duration;

use crate::{CaptureTarget, Codec, EncodedFrame, PlatformError, Size, VideoConfig};

/// What to capture: started by [`Platform::start_screen_capture`](crate::Platform::start_screen_capture).
/// Its `Debug` hides the restore token.
#[derive(Clone, PartialEq, Eq)]
pub struct CaptureRequest {
    /// Largest picture to send; capture scales down to fit.
    pub max_size: Size,
    /// Codecs the viewer decodes, most preferred first.
    pub codecs: Vec<Codec>,
    /// Token from an earlier share that skips the OS picker (Linux portal).
    pub restore_token: Option<String>,
    /// Name of the device the screen is shared with, for the OS surface
    /// that shows the share (Android's notification); may be empty.
    pub peer: String,
}

impl fmt::Debug for CaptureRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CaptureRequest")
            .field("max_size", &self.max_size)
            .field("codecs", &self.codecs)
            .field("restore_token", &self.restore_token.as_ref().map(|_| ".."))
            .finish()
    }
}

/// A running screen capture with its encoder. Dropping it stops capture
/// and closes the OS share (portal session, media projection).
pub trait ScreenCapture: Send {
    /// How frames are encoded now; it may change between frames (e.g. a
    /// resized screen), so callers compare it before sending each one.
    fn config(&self) -> VideoConfig;

    /// The newest frame captured since the last call; older ones are
    /// dropped before encoding. `Ok(None)` when none arrives within `wait`.
    ///
    /// # Errors
    /// [`PlatformError::Ended`] once the OS ended the share,
    /// [`PlatformError::Stopped`] once the user stopped it from the OS
    /// surface showing it; encoder or OS failures otherwise.
    fn next_frame(&mut self, wait: Duration) -> Result<Option<EncodedFrame>, PlatformError>;

    /// Aim capture and encoding at `target` from the next frame on.
    fn set_target(&mut self, target: CaptureTarget);

    /// Make the next frame a keyframe.
    fn keyframe(&mut self);

    /// Token that lets a later share skip the OS picker, if the OS issued
    /// one.
    fn restore_token(&self) -> Option<String>;
}
