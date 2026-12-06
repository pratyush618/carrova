//! The sharer's lock watch: while this screen is locked (or the OS cannot
//! say, failing closed) a session sends no frames.

use std::time::{Duration, Instant};

use carrova_platform::{Platform, ScreenLock};

/// How often a live session reads the lock state.
const POLL: Duration = Duration::from_secs(1);

/// The lock state a sharing session last read.
#[derive(Debug)]
pub(super) struct LockWatch {
    next: Instant,
    locked: bool,
}

impl LockWatch {
    /// A watch that reads the state at its first [`Self::poll`].
    pub(super) fn new(now: Instant) -> Self {
        Self {
            next: now,
            locked: false,
        }
    }

    /// Read the lock state if a poll is due; `Some(locked)` when it
    /// changed. Anything but [`ScreenLock::Unlocked`] counts as locked.
    pub(super) fn poll(&mut self, platform: &dyn Platform, now: Instant) -> Option<bool> {
        if now < self.next {
            return None;
        }
        self.next = now + POLL;
        let locked = platform.screen_lock() != ScreenLock::Unlocked;
        (locked != self.locked).then(|| {
            self.locked = locked;
            locked
        })
    }

    /// Whether the screen was locked at the last poll.
    pub(super) fn locked(&self) -> bool {
        self.locked
    }
}
