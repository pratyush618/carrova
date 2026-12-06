//! Pretend screen capture for [`FakePlatform`]: deterministic frames, no
//! clock. Each [`ScreenCapture::next_frame`] pull "captures" one new frame
//! and returns it at once (it never waits, so it never returns `Ok(None)`).
//! [`FakePlatform::capture_frames`] pretends the screen produced several
//! frames since the last pull; the next pull returns only the newest, so
//! "newest only" shows as a jump in the counter. A frame's `data` is its
//! capture number (from 1) as 8 big-endian bytes, codec VP8 passed
//! through; frames 1, 31, 61… are keys, as is the next one after
//! [`ScreenCapture::keyframe`] or [`FakePlatform::resize_capture`].
//! [`FakePlatform::frames_taken`] counts pulls, e.g. to see that a stalled
//! viewer stops the sharer pulling.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::FakePlatform;
use crate::{
    CaptureRequest, CaptureTarget, Codec, EncodedFrame, PlatformError, ScreenCapture, Size,
    VideoConfig,
};

/// What a fake capture went through, in order (see
/// [`FakePlatform::capture_events`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureEvent {
    /// A capture started.
    Started,
    /// [`ScreenCapture::set_target`] was called.
    Target(CaptureTarget),
    /// [`ScreenCapture::keyframe`] was called.
    Keyframe,
    /// The capture was dropped (share stopped).
    Dropped,
}

/// Frames per key when nothing asks for one sooner.
const KEY_INTERVAL: u64 = 30;
/// Presentation-time step: 30 fps.
const FRAME_US: u64 = 33_333;
/// Issued when a request brings no token of its own.
const FRESH_TOKEN: &str = "fake-restore-token";

/// Shared by clones of one fake (and its running capture), like the hooks.
#[derive(Debug, Default)]
pub(super) struct FakeScreen(Mutex<ScreenState>);

#[derive(Debug)]
struct ScreenState {
    encoders: Vec<Codec>,
    denied: bool,
    events: Vec<CaptureEvent>,
    size: Size,
    /// The running capture's viewer ([`CaptureRequest::peer`]).
    peer: Option<String>,
    /// Why the running capture's next pull fails, if it does.
    end: Option<fn() -> PlatformError>,
    /// Frames captured so far (the last frame's number).
    captured: u64,
    /// Frames the screen produced since the last pull ([`FakePlatform::capture_frames`]).
    pending: u64,
    force_key: bool,
    taken: u64,
}

impl Default for ScreenState {
    fn default() -> Self {
        Self {
            encoders: Vec::new(),
            denied: false,
            events: Vec::new(),
            size: Size { w: 0, h: 0 },
            peer: None,
            end: None,
            captured: 0,
            pending: 0,
            force_key: false,
            taken: 0,
        }
    }
}

impl FakeScreen {
    fn state(&self) -> MutexGuard<'_, ScreenState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn encoders(&self) -> Vec<Codec> {
        self.state().encoders.clone()
    }

    pub(super) fn start(
        self: &Arc<Self>,
        req: &CaptureRequest,
    ) -> Result<Box<dyn ScreenCapture>, PlatformError> {
        let mut s = self.state();
        if s.denied {
            return Err(PlatformError::Denied);
        }
        *s = ScreenState {
            encoders: std::mem::take(&mut s.encoders),
            events: std::mem::take(&mut s.events),
            size: req.max_size,
            peer: Some(req.peer.clone()),
            ..ScreenState::default()
        };
        s.events.push(CaptureEvent::Started);
        Ok(Box::new(FakeCapture {
            screen: Arc::clone(self),
            token: req
                .restore_token
                .clone()
                .unwrap_or_else(|| FRESH_TOKEN.to_owned()),
        }))
    }
}

/// The running capture [`FakeScreen::start`] hands out.
#[derive(Debug)]
struct FakeCapture {
    screen: Arc<FakeScreen>,
    token: String,
}

impl ScreenCapture for FakeCapture {
    fn config(&self) -> VideoConfig {
        VideoConfig {
            codec: Codec::Vp8,
            size: self.screen.state().size,
            description: None,
        }
    }

    fn next_frame(&mut self, _wait: Duration) -> Result<Option<EncodedFrame>, PlatformError> {
        let mut s = self.screen.state();
        if let Some(end) = s.end {
            return Err(end());
        }
        s.captured += s.pending.max(1);
        s.pending = 0;
        s.taken += 1;
        let n = s.captured;
        let key = std::mem::take(&mut s.force_key) || (n - 1).is_multiple_of(KEY_INTERVAL);
        Ok(Some(EncodedFrame {
            key,
            pts_us: n * FRAME_US,
            data: n.to_be_bytes().to_vec(),
        }))
    }

    fn set_target(&mut self, target: CaptureTarget) {
        self.screen
            .state()
            .events
            .push(CaptureEvent::Target(target));
    }

    fn keyframe(&mut self) {
        let mut s = self.screen.state();
        s.force_key = true;
        s.events.push(CaptureEvent::Keyframe);
    }

    fn restore_token(&self) -> Option<String> {
        Some(self.token.clone())
    }
}

impl Drop for FakeCapture {
    fn drop(&mut self) {
        self.screen.state().events.push(CaptureEvent::Dropped);
    }
}

impl FakePlatform {
    /// Make [`Platform::screen_encoders`](crate::Platform::screen_encoders)
    /// report `codecs` (default none). Capture works either way.
    pub fn set_screen_encoders(&self, codecs: Vec<Codec>) {
        self.screen.state().encoders = codecs;
    }

    /// Make the user refuse (`true`) every later
    /// [`Platform::start_screen_capture`](crate::Platform::start_screen_capture)
    /// with [`PlatformError::Denied`].
    pub fn deny_capture(&self, deny: bool) {
        self.screen.state().denied = deny;
    }

    /// Everything the captures went through, oldest first.
    #[must_use]
    pub fn capture_events(&self) -> Vec<CaptureEvent> {
        self.screen.state().events.clone()
    }

    /// The running capture's size (the largest it was asked for).
    #[must_use]
    pub fn capture_size(&self) -> Size {
        self.screen.state().size
    }

    /// Pretend the shared screen now has `size`: the running capture's
    /// config changes and its next frame is a key.
    pub fn resize_capture(&self, size: Size) {
        let mut s = self.screen.state();
        s.size = size;
        s.force_key = true;
    }

    /// Pretend the OS ended the share: the running capture's next pull
    /// fails with [`PlatformError::Ended`] (a new capture starts live).
    pub fn end_capture(&self) {
        self.screen.state().end = Some(|| PlatformError::Ended);
    }

    /// Pretend the user pressed Stop on the OS surface showing the share
    /// (Android's notification): the running capture's next pull fails
    /// with [`PlatformError::Stopped`] (a new capture starts live).
    pub fn stop_capture_by_user(&self) {
        self.screen.state().end = Some(|| PlatformError::Stopped);
    }

    /// The viewer the last capture was started for
    /// ([`CaptureRequest::peer`]); `None` before any capture.
    #[must_use]
    pub fn capture_peer(&self) -> Option<String> {
        self.screen.state().peer.clone()
    }

    /// Pretend the screen produced `n` frames since the last pull; the
    /// next pull returns only the newest of them.
    pub fn capture_frames(&self, n: u64) {
        self.screen.state().pending += n;
    }

    /// Frames pulled from the running capture
    /// ([`ScreenCapture::next_frame`] calls that returned one).
    #[must_use]
    pub fn frames_taken(&self) -> u64 {
        self.screen.state().taken
    }
}

#[cfg(test)]
#[path = "../../tests/fake/screen/unit.rs"]
mod tests;
