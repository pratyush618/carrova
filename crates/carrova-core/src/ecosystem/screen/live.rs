//! A live screen session on either side: holds its `Screen` lane (and, on
//! the sharer, the capture and its frames) until either side stops it, the
//! lane drops, the link ends or the OS ends the capture; then emits its one
//! [`ScreenEvent::Ended`].

use std::sync::Arc;
use std::time::{Duration, Instant};

use carrova_crypto::identity::DeviceId;
use carrova_link::{LinkError, ScreenMsg, SessionId, StopReason, recv_screen, send_screen};
use carrova_platform::{Codec, ScreenCapture};
use carrova_transport::{Stream, TransportError};

use super::ScreenEvent;
use super::frames::{SECOND, Sending, Session, Viewing};
use super::table::{Role, ScreenSessionId};
use crate::cancel::Cancel;
use crate::ecosystem::supervisor::Shared;
use crate::session::Event;

/// How long the viewer waits on the lane before sending the front-end's
/// answers (short: the sharer holds two frames until they come).
const VIEWER_SLICE: Duration = Duration::from_millis(5);
/// Silence on the lane after which this side sends a `Heartbeat`.
const HEARTBEAT: Duration = Duration::from_millis(500);

/// One approved session, about to go live.
pub(super) struct Live {
    pub(super) shared: Arc<Shared>,
    pub(super) id: ScreenSessionId,
    pub(super) device: DeviceId,
    /// The link it runs on.
    pub(super) generation: u64,
    /// The wire's id, which binds its `Video` lane.
    pub(super) session: SessionId,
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
        // The capture ends with `serve` (it owns the frames' sending).
        let reason = self.serve();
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

    /// Keep the lane (sharing: send the frames) until the session ends;
    /// why it did.
    fn serve(&mut self) -> StopReason {
        let mut sending = match self.capture.take().map(|c| self.sending(c)).transpose() {
            Ok(sending) => sending,
            Err(e) => {
                tracing::debug!(error = %e, "screen frames did not start");
                return self.tell(StopReason::Quit);
            }
        };
        let mut last_sent = Instant::now();
        let mut next_feedback = last_sent + SECOND;
        loop {
            if let Some((reason, tell)) = self.ending() {
                // Best effort: the peer reads a dropped lane as the end too.
                return if tell { self.tell(reason) } else { reason };
            }
            let wait = sending
                .as_ref()
                .map_or(VIEWER_SLICE, |s| s.wait(Instant::now()));
            let heard = match recv_screen(&mut self.stream, wait) {
                Ok(ScreenMsg::Stop { reason }) => return reason,
                Ok(msg) => Some(msg),
                Err(LinkError::Transport(TransportError::Timeout)) => None,
                // The lane dropped: the other side went away.
                Err(_) => return self.ending().map_or(StopReason::Quit, |(r, _)| r),
            };
            let now = Instant::now();
            let mut out = match &mut sending {
                Some(sending) => {
                    if let Some(msg) = &heard {
                        sending.heard(msg, now);
                    }
                    if let Some(reason) = sending.pump(now) {
                        let reason = self.ending().map_or(reason, |(r, _)| r);
                        return self.tell(reason);
                    }
                    sending.take_outbox()
                }
                None => {
                    if let Some(msg) = &heard {
                        self.viewer_heard(msg);
                    }
                    self.answers(now, &mut next_feedback)
                }
            };
            if out.is_empty() && last_sent.elapsed() >= HEARTBEAT {
                out.push(ScreenMsg::Heartbeat);
            }
            for msg in &out {
                if send_screen(&mut self.stream, msg).is_err() {
                    return self.ending().map_or(StopReason::Quit, |(r, _)| r);
                }
            }
            if !out.is_empty() {
                last_sent = now;
            }
        }
    }

    fn sending(&self, capture: Box<dyn ScreenCapture>) -> crate::error::Result<Sending> {
        let session = Session {
            id: self.id,
            device: self.device,
            generation: self.generation,
            session: self.session,
        };
        Sending::start(&self.shared, &session, capture)
    }

    /// Take the sharer's news on the `Screen` lane (a viewer).
    fn viewer_heard(&self, msg: &ScreenMsg) {
        let id = self.id;
        let event = match *msg {
            ScreenMsg::Quality { slow } => ScreenEvent::Quality { id, slow },
            ScreenMsg::Paused { reason } => {
                self.shared.screens.set_paused(id, true);
                ScreenEvent::Paused { id, reason }
            }
            ScreenMsg::Resumed => {
                self.shared.screens.set_paused(id, false);
                ScreenEvent::Resumed { id }
            }
            _ => return,
        };
        self.emit(event);
    }

    /// The viewer's answers due now: the front-end's, then each second a
    /// report.
    fn answers(&self, now: Instant, next_feedback: &mut Instant) -> Vec<ScreenMsg> {
        let report = now >= *next_feedback;
        if report {
            *next_feedback = now + SECOND;
        }
        let take = |v: &mut Viewing| {
            let mut answers = v.take_outbox();
            if report {
                answers.push(v.feedback());
            }
            answers
        };
        self.shared
            .screens
            .viewing(self.id, take)
            .unwrap_or_default()
    }

    /// Tell the peer the session ends for `reason` (best effort).
    fn tell(&mut self, reason: StopReason) -> StopReason {
        let _ = send_screen(&mut self.stream, &ScreenMsg::Stop { reason });
        reason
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
