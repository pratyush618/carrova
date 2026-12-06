//! The target's side: a linked device asks to see this screen (or to show
//! its own here). Only this side's settings decide: `screen` off or "Who
//! can ask: No one" declines unasked, `screen` on ("Always allow viewing")
//! lets a view through unasked, anything else, and every push, asks the
//! user. Once accepted the session runs on the lane's thread.

use std::sync::Arc;
use std::time::Duration;

use carrova_crypto::identity::DeviceId;
use carrova_link::{
    Feature, FeatureState, LinkError, ScreenAnswer, ScreenMsg, SessionId, SessionKind, pick_codec,
    recv_screen, send_screen,
};
use carrova_platform::{Codec, ScreenCapture, Size};
use carrova_transport::{Stream, TransportError};

use super::live::Live;
use super::table::{NewSession, Role, ScreenSessionId};
use super::{MAX_SIZE, WhoCanAsk, capture_failed, start_capture};
use crate::cancel::Cancel;
use crate::ecosystem::asks::{Answer, AskKind};
use crate::ecosystem::features::local;
use crate::ecosystem::supervisor::Shared;
use crate::error::{CoreError, Result};

/// How long the request may take to arrive on its lane.
const REQUEST_WAIT: Duration = Duration::from_secs(10);

/// The request as it arrived.
struct Request {
    push: bool,
    /// Codecs the viewer decodes (a view request).
    codecs: Vec<Codec>,
    max_size: Option<Size>,
}

/// Serve one `Screen` lane `device` opened on link `generation`: answer its
/// request and, once accepted, run the session until it ends.
pub(crate) fn serve(
    shared: &Arc<Shared>,
    device: DeviceId,
    generation: u64,
    closed: &Cancel,
    mut stream: Stream,
) -> Result<()> {
    let ScreenMsg::Request {
        kind,
        push,
        codecs,
        max_size,
    } = recv_screen(&mut stream, REQUEST_WAIT)?
    else {
        return Err(LinkError::Protocol("expected a screen request").into());
    };
    let request = Request {
        push,
        codecs,
        max_size,
    };
    let target = Target {
        shared,
        device,
        closed,
    };
    // 3a views only: control and the rest come later.
    if kind != SessionKind::View {
        return answer(&mut stream, ScreenAnswer::Unsupported);
    }
    let codec = match target.check(&request) {
        Ok(codec) => codec,
        Err(refusal) => return answer(&mut stream, refusal),
    };
    let role = if push { Role::Viewer } else { Role::Sharer };
    let new = NewSession {
        device,
        generation,
        role,
        kind,
        target: true,
        push,
    };
    let Some(id) = shared.screens.insert(new) else {
        return answer(&mut stream, ScreenAnswer::Busy);
    };
    let live = target.approve(id, &request, codec, &mut stream);
    match live {
        Ok(Some(Approved {
            codec,
            session,
            capture,
        })) => {
            Live {
                shared: Arc::clone(shared),
                id,
                device,
                generation,
                session,
                role,
                codec,
                closed: closed.clone(),
                stream,
                capture,
            }
            .run();
            Ok(())
        }
        Ok(None) => {
            shared.screens.remove(id);
            Ok(())
        }
        Err(e) => {
            shared.screens.remove(id);
            Err(e)
        }
    }
}

/// Whether the requester withdrew its request: it sent `Stop` or dropped
/// the lane (anything else it sends while waiting is skipped).
fn request_gone(stream: &mut Stream) -> bool {
    match recv_screen(stream, Duration::from_millis(1)) {
        Ok(ScreenMsg::Stop { .. }) => true,
        Ok(_) | Err(LinkError::Transport(TransportError::Timeout)) => false,
        Err(_) => true,
    }
}

fn answer(stream: &mut Stream, answer: ScreenAnswer) -> Result<()> {
    Ok(send_screen(stream, &ScreenMsg::Answer(answer))?)
}

/// An accepted session, ready to go live.
struct Approved {
    /// The frames' codec.
    codec: Codec,
    /// The wire's id.
    session: SessionId,
    /// This screen's capture, if it is the one seen.
    capture: Option<Box<dyn ScreenCapture>>,
}

/// This device, asked for a session.
struct Target<'a> {
    shared: &'a Arc<Shared>,
    device: DeviceId,
    closed: &'a Cancel,
}

impl Target<'_> {
    fn screen(&self) -> FeatureState {
        local(self.shared, &self.device, Feature::Screen)
    }

    /// The refusal this side answers without asking, if any; else the
    /// codec this screen will be sent in (a view).
    fn check(&self, request: &Request) -> std::result::Result<Option<Codec>, ScreenAnswer> {
        // The lane may have come in on `input` alone.
        if self.screen() == FeatureState::Off {
            return Err(ScreenAnswer::Decline);
        }
        if request.push {
            return Ok(None);
        }
        if self.shared.screen_settings().who_can_ask == WhoCanAsk::NoOne {
            return Err(ScreenAnswer::Decline);
        }
        let encoders = self.shared.platform().screen_encoders();
        pick_codec(&encoders, &request.codecs)
            .map(Some)
            .ok_or(ScreenAnswer::Unsupported)
    }

    /// Ask the user (unless "Always allow viewing" covers it), then accept
    /// and, sharing, start the capture: the session's codec and capture,
    /// or `None` once it was refused or never started.
    fn approve(
        &self,
        id: ScreenSessionId,
        request: &Request,
        codec: Option<Codec>,
        stream: &mut Stream,
    ) -> Result<Option<Approved>> {
        let asked = request.push || self.screen() != FeatureState::On;
        if asked {
            let kind = AskKind::Screen {
                session: SessionKind::View,
                push: request.push,
            };
            let sink = &**self.shared.engine.sink();
            let expiry = self.shared.config.ask_expiry;
            let withdrawn = || {
                self.closed.is_cancelled()
                    || self.shared.screens.stopping(id).is_some()
                    || request_gone(stream)
            };
            let given = self
                .shared
                .asks
                .ask(sink, self.device, kind, expiry, withdrawn);
            let refusal = match given {
                Some(Answer::Accept) => None,
                Some(Answer::Decline) => Some(ScreenAnswer::Decline),
                None => Some(ScreenAnswer::Expired),
            };
            if let Some(refusal) = refusal {
                // Best effort: a withdrawn request may have dropped the lane.
                let _ = answer(stream, refusal);
                return Ok(None);
            }
        }
        // Stopped (or the policy turned off) while the user was asked.
        if self.shared.screens.stopping(id).is_some() {
            answer(stream, ScreenAnswer::Decline)?;
            return Ok(None);
        }
        let mut session = [0; 16];
        getrandom::fill(&mut session).map_err(|_| CoreError::Random)?;
        let session = SessionId(session);
        let decoders = self.shared.decoders();
        let accept = match codec {
            // A view: this screen is sent.
            Some(codec) => ScreenAnswer::Accept {
                session,
                codec: Some(codec),
                codecs: Vec::new(),
                max_size: None,
            },
            // A push: this device views.
            None => ScreenAnswer::Accept {
                session,
                codec: None,
                codecs: decoders.clone(),
                max_size: Some(MAX_SIZE),
            },
        };
        self.shared.screens.approved(id, session);
        answer(stream, accept)?;
        let Some(codec) = codec else {
            // The sharer picks one of `decoders`: the video's config names
            // it ([`super::FrameSink::config`]); this is the likeliest.
            return Ok(Some(Approved {
                codec: decoders.first().copied().unwrap_or(Codec::Vp8),
                session,
                capture: None,
            }));
        };
        // The OS prompt (portal, MediaProjection) comes after ours.
        match start_capture(self.shared, &self.device, codec, request.max_size) {
            Ok(capture) => Ok(Some(Approved {
                codec,
                session,
                capture: Some(capture),
            })),
            Err(e) => {
                tracing::debug!(error = %e, "screen capture did not start");
                let reason = capture_failed(&e);
                let _ = send_screen(stream, &ScreenMsg::Stop { reason });
                Ok(None)
            }
        }
    }
}
