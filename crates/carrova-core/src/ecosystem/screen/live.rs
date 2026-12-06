//! A live screen session on either side: holds its `Screen` lane (and, on
//! the sharer, the capture) until either side stops it, the lane drops or
//! the link ends; then emits its one [`ScreenEvent::Ended`].

use std::sync::Arc;
use std::time::{Duration, Instant};

use carrova_crypto::identity::DeviceId;
use carrova_link::{LinkError, ScreenMsg, StopReason, recv_screen, send_screen};
use carrova_platform::{Codec, ScreenCapture};
use carrova_transport::{Stream, TransportError};

use super::ScreenEvent;
use super::table::{Role, ScreenSessionId};
use crate::cancel::Cancel;
use crate::ecosystem::supervisor::Shared;
use crate::session::Event;

/// How long the loop waits on the lane before checking for a stop.
const SLICE: Duration = Duration::from_millis(50);
/// Silence on the lane after which this side sends a `Heartbeat`.
const HEARTBEAT: Duration = Duration::from_millis(500);

/// One approved session, about to go live.
pub(super) struct Live {
    pub(super) shared: Arc<Shared>,
    pub(super) id: ScreenSessionId,
    pub(super) device: DeviceId,
    pub(super) role: Role,
    pub(super) codec: Codec,
    /// The link's close signal.
    pub(super) closed: Cancel,
    pub(super) stream: Stream,
    /// The sharer's capture: dropping it stops the OS share.
    pub(super) capture: Option<Box<dyn ScreenCapture>>,
}

impl Live {
    /// Run until it ends; every end drops the capture, then emits one
    /// [`ScreenEvent::Ended`].
    pub(super) fn run(mut self) {
        let screens = &self.shared.screens;
        screens.go_live(self.id);
        let size = self.capture.as_ref().map(|c| c.config().size);
        self.emit(ScreenEvent::Live {
            id: self.id,
            device: self.device,
            role: self.role,
            codec: self.codec,
            size,
        });
        let reason = self.serve();
        drop(self.capture.take());
        let since = self.shared.screens.remove(self.id);
        let seconds = since.map_or(0, |s| {
            u32::try_from(s.elapsed().as_secs()).unwrap_or(u32::MAX)
        });
        tracing::debug!(role = ?self.role, ?reason, seconds, "screen session ended");
        self.emit(ScreenEvent::Ended {
            id: self.id,
            device: self.device,
            role: self.role,
            seconds,
            reason,
        });
    }

    fn emit(&self, event: ScreenEvent) {
        self.shared.emit(Event::ScreenSession(event));
    }

    /// Keep the lane until the session ends; why it did.
    fn serve(&mut self) -> StopReason {
        let mut last_sent = Instant::now();
        loop {
            if let Some((reason, tell)) = self.ending() {
                if tell {
                    // Best effort: the peer reads a dropped lane as the end too.
                    let _ = send_screen(&mut self.stream, &ScreenMsg::Stop { reason });
                }
                return reason;
            }
            match recv_screen(&mut self.stream, SLICE) {
                Ok(ScreenMsg::Stop { reason }) => return reason,
                Ok(_) | Err(LinkError::Transport(TransportError::Timeout)) => {}
                // The lane dropped: the other side went away.
                Err(_) => return self.ending().map_or(StopReason::Quit, |(r, _)| r),
            }
            if last_sent.elapsed() >= HEARTBEAT {
                if send_screen(&mut self.stream, &ScreenMsg::Heartbeat).is_err() {
                    return self.ending().map_or(StopReason::Quit, |(r, _)| r);
                }
                last_sent = Instant::now();
            }
        }
    }

    /// Why this side ends the session now, if it does, and whether the
    /// peer is still there to be told.
    fn ending(&self) -> Option<(StopReason, bool)> {
        let shared = &self.shared;
        if shared.stop.is_cancelled() {
            return Some((StopReason::Quit, true));
        }
        if self.closed.is_cancelled() {
            let forgotten = !shared.peers().iter().any(|p| p.id() == self.device);
            let reason = if forgotten {
                StopReason::Policy
            } else {
                StopReason::Quit
            };
            return Some((reason, false));
        }
        shared.screens.stopping(self.id).map(|r| (r, true))
    }
}
