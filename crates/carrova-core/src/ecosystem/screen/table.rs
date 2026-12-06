//! The screen sessions of this device, pending and live, keyed by the
//! link they run on: who may start one (at most one shared screen per
//! device, one session per peer), which `Video` lane belongs to which, and
//! the stop requests their threads pick up.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use carrova_crypto::identity::DeviceId;
use carrova_link::{SessionId, SessionKind, StopReason};
use serde::{Deserialize, Serialize};

use super::frames::{FrameOutcome, Viewing};

/// This device's handle of one screen session, for front-ends (events,
/// [`super::super::Supervisor::stop_screen`]). Local only: never the wire's
/// [`SessionId`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ScreenSessionId(u64);

/// This device's side of a screen session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename = "ScreenRole"))]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// This screen is seen: the indicator shows while it is live.
    Sharer,
    /// This device sees the other one's screen.
    Viewer,
}

impl Role {
    /// The other side's role.
    pub(crate) fn other(self) -> Self {
        match self {
            Self::Sharer => Self::Viewer,
            Self::Viewer => Self::Sharer,
        }
    }
}

/// A live screen session ([`super::super::Supervisor::screen_sessions`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScreenSessionView {
    /// Its handle.
    pub id: ScreenSessionId,
    /// The other device.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub device: DeviceId,
    /// This device's side.
    pub role: Role,
    /// What it is for.
    pub kind: SessionKind,
    /// When it went live, in milliseconds since the Unix epoch.
    pub since_ms: u64,
    /// Whether the sharer paused it.
    pub paused: bool,
}

/// One session, from its request to its end.
#[derive(Debug)]
struct Entry {
    id: ScreenSessionId,
    device: DeviceId,
    /// The link it runs on.
    generation: u64,
    role: Role,
    kind: SessionKind,
    /// Whether this device was asked (its policy and settings govern it).
    target: bool,
    /// Whether the sharer asked (the viewer is the target).
    push: bool,
    /// Drawn by the target once approved.
    session: Option<SessionId>,
    /// Since when it is live (monotonic, wall clock in ms).
    live: Option<(Instant, u64)>,
    /// Why it was asked to end, once it was.
    stop: Option<StopReason>,
    /// The sharer paused it (locked).
    paused: bool,
    /// The frames this side views (a viewer).
    viewing: Viewing,
}

/// Who a new session is with, and this side's part in it.
#[derive(Debug, Clone, Copy)]
pub(super) struct NewSession {
    pub(super) device: DeviceId,
    pub(super) generation: u64,
    pub(super) role: Role,
    pub(super) kind: SessionKind,
    pub(super) target: bool,
    pub(super) push: bool,
}

/// The screen sessions of this device.
#[derive(Debug, Default)]
pub(crate) struct Sessions {
    next: AtomicU64,
    entries: Mutex<Vec<Entry>>,
}

impl Sessions {
    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Add a session (pending until [`Self::go_live`]); `None` (busy) if
    /// one already runs with that device, or this screen is already
    /// shared and `new` would share it too.
    pub(super) fn insert(&self, new: NewSession) -> Option<ScreenSessionId> {
        let mut entries = self.lock();
        let busy = entries.iter().any(|e| {
            e.device == new.device || (new.role == Role::Sharer && e.role == Role::Sharer)
        });
        if busy {
            return None;
        }
        let id = ScreenSessionId(self.next.fetch_add(1, Ordering::Relaxed));
        entries.push(Entry {
            id,
            device: new.device,
            generation: new.generation,
            role: new.role,
            kind: new.kind,
            target: new.target,
            push: new.push,
            session: None,
            live: None,
            stop: None,
            paused: false,
            viewing: Viewing::default(),
        });
        Some(id)
    }

    /// Bind `id` to the wire session the target drew.
    pub(super) fn approved(&self, id: ScreenSessionId, session: SessionId) {
        if let Some(e) = self.lock().iter_mut().find(|e| e.id == id) {
            e.session = Some(session);
        }
    }

    /// Mark `id` live now.
    pub(super) fn go_live(&self, id: ScreenSessionId) {
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        if let Some(e) = self.lock().iter_mut().find(|e| e.id == id) {
            e.live = Some((Instant::now(), wall));
        }
    }

    /// Mark `id` paused (or running again).
    pub(super) fn set_paused(&self, id: ScreenSessionId, paused: bool) {
        if let Some(e) = self.lock().iter_mut().find(|e| e.id == id) {
            e.paused = paused;
        }
    }

    /// Forget `id`; how long it was live, if it was.
    pub(super) fn remove(&self, id: ScreenSessionId) -> Option<Instant> {
        let mut entries = self.lock();
        let at = entries.iter().position(|e| e.id == id)?;
        entries.swap_remove(at).live.map(|(since, _)| since)
    }

    /// Why `id` was asked to end, once it was.
    pub(super) fn stopping(&self, id: ScreenSessionId) -> Option<StopReason> {
        self.lock().iter().find(|e| e.id == id).and_then(|e| e.stop)
    }

    /// Whether `id` still runs (and was not asked to end).
    pub(super) fn running(&self, id: ScreenSessionId) -> bool {
        self.lock().iter().any(|e| e.id == id && e.stop.is_none())
    }

    /// Run `f` on the frames viewer session `id` views; `None` if no such
    /// session runs.
    pub(super) fn viewing<R>(
        &self,
        id: ScreenSessionId,
        f: impl FnOnce(&mut Viewing) -> R,
    ) -> Option<R> {
        let mut entries = self.lock();
        let entry = entries
            .iter_mut()
            .find(|e| e.id == id && e.role == Role::Viewer && e.stop.is_none())?;
        Some(f(&mut entry.viewing))
    }

    /// The front-end is done with frame `seq` of viewer session `id`;
    /// `false` if no such session runs.
    pub(crate) fn frame_done(&self, id: ScreenSessionId, seq: u64, outcome: FrameOutcome) -> bool {
        let now = Instant::now();
        self.viewing(id, |v| v.done(seq, outcome, now)).is_some()
    }

    /// Ask `id` to end for `reason`; `false` if it is gone.
    pub(crate) fn stop(&self, id: ScreenSessionId, reason: StopReason) -> bool {
        self.stop_where(reason, |e| e.id == id) > 0
    }

    /// Ask every session to end (the user stopped them all).
    pub(crate) fn stop_all(&self) {
        self.stop_where(StopReason::User, |_| true);
    }

    /// `device` may no longer see (or push to) this one: end the sessions
    /// it asked this device for.
    pub(crate) fn policy_off(&self, device: &DeviceId) {
        self.stop_where(StopReason::Policy, |e| e.target && e.device == *device);
    }

    /// Nobody may ask to see this screen any more: end the views asked of
    /// it.
    pub(crate) fn no_one_may_ask(&self) {
        self.stop_where(StopReason::Policy, |e| e.target && !e.push);
    }

    /// Ask the sessions matching `which` to end (a first reason sticks).
    fn stop_where(&self, reason: StopReason, which: impl Fn(&Entry) -> bool) -> usize {
        let mut entries = self.lock();
        let matching = entries.iter_mut().filter(|e| which(e));
        matching.map(|e| e.stop.get_or_insert(reason)).count()
    }

    /// The live session on link `generation` approved as `session` whose
    /// other side, the opener of a lane, holds `opener`'s role.
    pub(crate) fn for_video(
        &self,
        generation: u64,
        session: SessionId,
        opener: Role,
    ) -> Option<ScreenSessionId> {
        self.lock()
            .iter()
            .find(|e| {
                e.generation == generation
                    && e.session == Some(session)
                    && e.role == opener.other()
                    && e.live.is_some()
                    && e.stop.is_none()
            })
            .map(|e| e.id)
    }

    /// The live sessions, for front-ends.
    pub(crate) fn views(&self) -> Vec<ScreenSessionView> {
        self.lock()
            .iter()
            .filter_map(|e| {
                let (_, since_ms) = e.live?;
                Some(ScreenSessionView {
                    id: e.id,
                    device: e.device,
                    role: e.role,
                    kind: e.kind,
                    since_ms,
                    paused: e.paused,
                })
            })
            .collect()
    }
}
