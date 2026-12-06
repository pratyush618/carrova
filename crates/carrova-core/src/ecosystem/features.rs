//! What runs over a link: the lanes a device opens to this one (each
//! checked against this side's policy before anything past its first
//! frame is read), and the policy this side sends.
//!
//! Never logs clipboard contents, file names or URLs: file-lane failures
//! are logged by [`FileFailure`] only (their errors may hold a path).

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use carrova_crypto::identity::DeviceId;
use carrova_link::{
    ClipItem, Feature, FeatureState, FileOffer, LaneGate, LaneKind, LinkError, OfferAnswer,
    PolicyUpdate, ReceivedHandoff, RefuseReason, RingMsg, SessionId, accept_lane, open_lane,
    receive_file, recv_clip, recv_handoff, recv_policy, recv_ring, send_policy, serve_ping,
};
use carrova_platform::{ClipContent, ClipKind, PlatformError};
use carrova_transport::{Connection, ProtocolViolation, Stream, TransportError};
use serde::{Deserialize, Serialize};

use super::asks::{Answer, AskKind};
use super::clip::lock_clips;
use super::phone::give::{self, Gives};
use super::phone::mirror;
use super::sink::Download;
use super::supervisor::Shared;
use crate::cancel::Cancel;
use crate::devices::KnownDevices;
use crate::error::{CoreError, Result};
use crate::session::Event;

/// How long a lane loop waits for the next lane before waiting again
/// (long: a lane arriving at the deadline would be dropped).
const LANE_WAIT: Duration = Duration::from_secs(600);
/// How long a policy document may take to arrive on its lane.
const POLICY_WAIT: Duration = Duration::from_secs(10);
/// Longest media type passed on to the OS.
const MAX_MIME: usize = 127;

/// Why a file did not arrive ([`Event::FileFailed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum FileFailure {
    /// The link dropped or the other device stopped answering.
    DeviceLeft,
    /// The other device said no, did not answer, or does not take files.
    Refused,
    /// Reading, writing or the transfer itself failed.
    Failed,
}

impl FileFailure {
    pub(super) fn of(e: &CoreError) -> Self {
        match e {
            CoreError::Link(e) => Self::of_link(e),
            CoreError::Transport(_) | CoreError::NotLinked => Self::DeviceLeft,
            CoreError::FeatureOff(_) => Self::Refused,
            _ => Self::Failed,
        }
    }

    fn of_link(e: &LinkError) -> Self {
        match e {
            LinkError::Transport(_) => Self::DeviceLeft,
            LinkError::Declined | LinkError::Expired | LinkError::Refused(_) => Self::Refused,
            _ => Self::Failed,
        }
    }
}

/// Largest id a JavaScript number holds exactly (2^53 - 1): offer ids
/// reach the webview in events, and come back from it for a retry.
const MAX_JS_ID: u64 = (1 << 53) - 1;

/// A random offer id, exact as a JavaScript number.
pub(super) fn offer_id() -> Result<u64> {
    let mut b = [0; 8];
    getrandom::fill(&mut b).map_err(|_| CoreError::Random)?;
    Ok(u64::from_le_bytes(b) & MAX_JS_ID)
}

/// Send this side's policy for `device`, with this device's current name,
/// on a new `Policy` lane; a failure is logged (the link dropping redoes it
/// at the next link).
pub(super) fn push_policy(shared: &Shared, device: &DeviceId, conn: &Connection) {
    let Some(doc) = shared
        .peers()
        .iter()
        .find(|p| p.id() == *device)
        .map(|p| p.local.clone())
    else {
        return;
    };
    let update = PolicyUpdate {
        doc,
        name: crate::about::device_name(shared.platform().as_ref()),
    };
    let sent = open_lane(conn, LaneKind::Policy).and_then(|mut s| send_policy(&mut s, &update));
    if let Err(e) = sent {
        tracing::debug!(error = %e, "policy not sent");
    }
}

/// Admits the lanes this side's policy for the device allows.
struct Gate<'a> {
    shared: &'a Shared,
    device: DeviceId,
    /// The link the lanes come in on.
    generation: u64,
}

impl Gate<'_> {
    fn local(&self, feature: Feature) -> FeatureState {
        local(self.shared, &self.device, feature)
    }
}

impl LaneGate for Gate<'_> {
    fn admit(
        &self,
        kind: LaneKind,
        session: Option<SessionId>,
    ) -> std::result::Result<(), RefuseReason> {
        let off = |f| self.local(f) == FeatureState::Off;
        let refused = match kind {
            LaneKind::Policy | LaneKind::Ping => false,
            LaneKind::Clipboard => off(Feature::Clipboard),
            // A handed-off file arrives on a `File` lane too.
            LaneKind::File => off(Feature::Files) && off(Feature::Handoff),
            LaneKind::Handoff => off(Feature::Handoff),
            LaneKind::Ring => off(Feature::Ring),
            LaneKind::Notify => off(Feature::Notifications),
            LaneKind::Messages => off(Feature::Messages),
            LaneKind::Calls => off(Feature::Calls),
            // Session control: only where an indicator can show, and to
            // a device that may see (or push to) this one.
            LaneKind::Screen => {
                !self.shared.config.screen_sessions || (off(Feature::Screen) && off(Feature::Input))
            }
            // Frames of a live session on this link, from its sharer.
            LaneKind::Video => session.is_none_or(|s| {
                let sharer = super::screen::Role::Sharer;
                (self.shared.screens)
                    .for_video(self.generation, s, sharer)
                    .is_none()
            }),
            // Control comes in 3b.
            LaneKind::Input => true,
        };
        if refused {
            Err(RefuseReason::NotAllowed)
        } else {
            Ok(())
        }
    }
}

/// This side's setting of `feature` for `device` (off once forgotten).
pub(super) fn local(shared: &Shared, device: &DeviceId, feature: Feature) -> FeatureState {
    shared
        .peers()
        .iter()
        .find(|p| p.id() == *device)
        .map_or(FeatureState::Off, |p| p.local.get(feature))
}

/// Serve the lanes `device` opens on `conn` until the link ends; returns
/// why it ended. Each lane runs on its own thread.
pub(super) fn serve(
    shared: &Arc<Shared>,
    device: DeviceId,
    conn: &Connection,
    generation: u64,
    closed: &Cancel,
) -> LinkError {
    let gate = Gate {
        shared,
        device,
        generation,
    };
    loop {
        match accept_lane(conn, &gate, LANE_WAIT) {
            Ok((kind, session, stream)) => {
                let lane = Lane {
                    shared: Arc::clone(shared),
                    device,
                    generation,
                    closed: closed.clone(),
                };
                if let Err(e) =
                    shared.spawn("carrova-link-lane", move || lane.run(kind, session, stream))
                {
                    tracing::warn!(error = %e, "lane dropped");
                }
            }
            Err(e) if ends_link(&e) => return e,
            Err(_) => {}
        }
    }
}

/// Whether `e` from accepting a lane means the connection is gone (else
/// only that lane failed, or none came in time).
fn ends_link(e: &LinkError) -> bool {
    matches!(
        e,
        LinkError::Transport(
            TransportError::PeerLost
                | TransportError::Superseded
                | TransportError::Cancelled
                | TransportError::PeerCancelled
                | TransportError::LinkFailed
                | TransportError::Violation(ProtocolViolation::PeerClosed)
                | TransportError::Io(_)
                | TransportError::Internal(_)
        )
    )
}

/// One accepted lane from `device`.
struct Lane {
    shared: Arc<Shared>,
    device: DeviceId,
    generation: u64,
    closed: Cancel,
}

impl Lane {
    fn run(self, kind: LaneKind, session: Option<SessionId>, stream: Stream) {
        let served = match kind {
            LaneKind::Policy => self.policy(stream),
            LaneKind::Ping => serve_ping(stream).map_err(CoreError::from),
            LaneKind::Clipboard => self.clipboard(stream),
            LaneKind::File => return self.file(stream),
            LaneKind::Handoff => self.handoff(stream),
            LaneKind::Ring => self.ring(stream),
            LaneKind::Notify => {
                give::serve_notify(&self.shared, self.device, self.generation, stream)
            }
            LaneKind::Messages => {
                give::serve_messages(&self.shared, self.device, self.generation, stream)
            }
            LaneKind::Calls => {
                give::serve_calls(&self.shared, self.device, self.generation, stream)
            }
            LaneKind::Screen => super::screen::serve(
                &self.shared,
                self.device,
                self.generation,
                &self.closed,
                stream,
            ),
            LaneKind::Video => {
                super::screen::receive(&self.shared, self.generation, session, stream)
            }
            // The gate refuses it (control comes in 3b).
            LaneKind::Input => return,
        };
        if let Err(e) = served {
            tracing::debug!(lane = ?kind, error = %e, "lane failed");
        }
    }

    fn emit(&self, event: Event) {
        self.shared.emit(event);
    }

    /// Ask the user about `kind`; `None` once it expired or the link closed.
    fn ask(&self, kind: AskKind) -> OfferAnswer {
        let sink = &**self.shared.engine.sink();
        let expiry = self.shared.config.ask_expiry;
        match self
            .shared
            .asks
            .ask(sink, self.device, kind, expiry, &self.closed)
        {
            Some(Answer::Accept) => OfferAnswer::Accept { resume_from: 0 },
            Some(Answer::Decline) => OfferAnswer::Decline,
            None => OfferAnswer::Expired,
        }
    }

    /// Run `f` on this lane's link, if it is still the live one.
    fn with_link<T>(&self, f: impl FnOnce(&mut super::peer::Link) -> T) -> Option<T> {
        self.shared.with_link(&self.device, self.generation, f)
    }

    /// Take the device's policy and name; send it the phone state it now
    /// takes.
    fn policy(&self, mut stream: Stream) -> Result<()> {
        let PolicyUpdate { doc, name } = recv_policy(&mut stream, POLICY_WAIT)?;
        let changed = {
            let mut peers = self.shared.peers();
            let peer = peers.iter_mut().find(|p| p.id() == self.device);
            peer.and_then(|p| {
                let link = p
                    .link
                    .as_mut()
                    .filter(|l| l.generation == self.generation)?;
                // Under the peers lock, so a newer link's name never lands
                // before this older one's.
                if let Some(name) = name.and_then(|name| self.follow_name(&name)) {
                    p.record.name = name;
                }
                let before = Gives::of(&p.local, link.remote.as_ref());
                link.remote = Some(doc);
                let cleared = link.mirror.follow_policy(&p.local, link.remote.as_ref());
                Some((
                    Gives::of(&p.local, link.remote.as_ref()).since(before),
                    cleared,
                ))
            })
        };
        if let Some((gives, cleared)) = changed {
            self.emit(Event::PolicyChanged {
                device: self.device,
            });
            mirror::cleared(&self.shared, self.device, cleared);
            gives.send(&self.shared, self.device);
        }
        Ok(())
    }

    /// Store the name the device announces as its own unless the user
    /// renamed it; the new name if it changed. A failure is logged: the
    /// old name stays until the next policy.
    fn follow_name(&self, announced: &str) -> Option<String> {
        let platform = &**self.shared.platform();
        KnownDevices::open(platform)
            .and_then(|known| known.follow_name(platform, &self.device, announced))
            .inspect_err(|e| tracing::warn!(error = %e, "device name not updated"))
            .ok()
            .flatten()
    }

    fn clipboard(&self, stream: Stream) -> Result<()> {
        let item = recv_clip(stream)?;
        let content = match &item {
            ClipItem::Text(t) => (ClipKind::Text, t.as_bytes().to_vec()),
            ClipItem::Png(p) => (ClipKind::Png, p.clone()),
        };
        let content = ClipContent {
            kind: content.0,
            bytes: content.1,
            sensitive: false,
        };
        let note = {
            // Before the write, so the watch does not send it back.
            let mut clips = lock_clips(&self.shared);
            clips.received(content.clone(), item);
            clips.settings().show_note
        };
        self.shared.platform().clipboard_write(&content)?;
        self.emit(Event::ClipReceived {
            device: self.device,
            note,
        });
        Ok(())
    }

    fn file(&self, stream: Stream) {
        let offered = Arc::new(OnceLock::<FileOffer>::new());
        let mut handoff = false;
        let mut decide = |offer: &FileOffer| {
            let _ = offered.set(offer.clone());
            if self.take_handoff_file(offer) {
                handoff = true;
                return OfferAnswer::Accept { resume_from: 0 };
            }
            if local(&self.shared, &self.device, Feature::Files) == FeatureState::Off {
                return OfferAnswer::Decline;
            }
            self.ask(AskKind::File {
                name: offer.name.clone(),
                size: offer.size,
            })
        };
        let sink = Box::new(Download::new(
            Arc::clone(self.shared.platform()),
            Arc::clone(&offered),
        ));
        let mut progress = |done| {
            if let Some(o) = offered.get() {
                self.emit(Event::FileProgress {
                    device: self.device,
                    id: o.id,
                    done,
                    total: o.size,
                });
            }
        };
        let received = receive_file(stream, &mut decide, sink, &mut progress);
        let Some(id) = offered.get().map(|o| o.id) else {
            return;
        };
        let device = self.device;
        match received {
            Ok(path) => {
                if handoff {
                    self.open(|p| p.open_path(&path));
                }
                self.emit(Event::FileSaved { device, id, path });
            }
            Err(LinkError::Declined | LinkError::Expired) => {}
            Err(e) => {
                let reason = FileFailure::of_link(&e);
                tracing::debug!(?reason, "file not received");
                self.emit(Event::FileFailed {
                    device,
                    id,
                    reason,
                    retry: false,
                });
            }
        }
    }

    /// Whether `offer` is the file of a handoff accepted on this link
    /// (the id, size and safe name the user accepted; each is taken once).
    /// Any other file is asked about on its own.
    fn take_handoff_file(&self, offer: &FileOffer) -> bool {
        self.with_link(|l| {
            let due = l
                .handoff_files
                .iter()
                .position(|f| (f.id, f.size, &f.name) == (offer.id, offer.size, &offer.name));
            due.map(|i| l.handoff_files.swap_remove(i)).is_some()
        })
        .unwrap_or(false)
    }

    fn handoff(&self, stream: Stream) -> Result<()> {
        let mut decide = |h: &ReceivedHandoff| {
            let kind = match h {
                ReceivedHandoff::Url(url) => AskKind::Handoff {
                    url_host: Some(host(url.as_str()).to_owned()),
                    file: None,
                },
                ReceivedHandoff::File(offer) => AskKind::Handoff {
                    url_host: None,
                    file: Some(offer.name.clone()),
                },
            };
            let answer = self.ask(kind);
            if let (OfferAnswer::Accept { .. }, ReceivedHandoff::File(offer)) = (answer, h) {
                // Recorded before the answer goes out: the file lane follows it.
                self.with_link(|l| l.handoff_files.push(offer.clone()));
            }
            answer
        };
        if let Some(ReceivedHandoff::Url(url)) = recv_handoff(stream, &mut decide)? {
            self.open(|p| p.open_url(url.as_str()));
        }
        Ok(())
    }

    /// Open something handed off ([`Event::HandoffOpened`]).
    fn open(
        &self,
        f: impl FnOnce(&dyn carrova_platform::Platform) -> std::result::Result<(), PlatformError>,
    ) {
        match f(&**self.shared.platform()) {
            Ok(()) => self.emit(Event::HandoffOpened {
                device: self.device,
            }),
            Err(e) => tracing::warn!(error = %e, "could not open a handoff"),
        }
    }

    fn ring(&self, stream: Stream) -> Result<()> {
        let platform = self.shared.platform();
        let device = self.device;
        match recv_ring(stream)? {
            RingMsg::Start { seconds } => {
                platform.ring(seconds)?;
                self.emit(Event::RingStarted { device });
            }
            RingMsg::Stop => {
                platform.stop_ring()?;
                self.emit(Event::RingStopped { device });
            }
        }
        Ok(())
    }
}

/// The host of a checked URL (`scheme://host[:port]/…`, as normalised by
/// [`carrova_link::check_url`]).
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => authority.split(':').next().unwrap_or(authority),
    }
}

/// `mime` if it looks like `type/subtype` and is short, else `None`.
pub(super) fn clean_mime(mime: Option<&str>) -> Option<String> {
    let mime = mime?;
    let token = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&b))
    };
    let (kind, sub) = mime.split_once('/')?;
    (mime.len() <= MAX_MIME && token(kind) && token(sub)).then(|| mime.to_owned())
}

#[cfg(test)]
#[path = "../../tests/ecosystem/features/unit.rs"]
mod tests;
