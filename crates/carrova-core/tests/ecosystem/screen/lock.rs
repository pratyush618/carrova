//! A shared screen pauses while the sharer is locked (or cannot tell):
//! no frames are taken, both sides hear `Paused { Locked }`; unlocking
//! resumes with a keyframe and no new ask.

use std::thread;
use std::time::Duration;

use carrova_core::Event;
use carrova_core::ecosystem::ScreenEvent;
use carrova_link::PauseReason;
use carrova_platform::ScreenLock;
use carrova_platform::fake::CaptureEvent;

use super::frames::Viewing;
use super::sessions::{screen_events, wait_screen};

fn paused(e: &ScreenEvent) -> bool {
    matches!(
        e,
        ScreenEvent::Paused {
            reason: PauseReason::Locked,
            ..
        }
    )
}

fn resumed(e: &ScreenEvent) -> bool {
    matches!(e, ScreenEvent::Resumed { .. })
}

/// Lock the sharer with `lock`: both sides pause and no frame is taken.
fn pauses_on(v: &Viewing, lock: ScreenLock) {
    v.decode_while(|| v.sink.frames().len() >= 2);
    v.high.platform.inner.set_screen_lock(lock);

    wait_screen(&v.high, "sharer paused", paused);
    wait_screen(&v.low, "viewer paused", paused);
    assert!(v.sh.screen_sessions()[0].paused);
    assert!(v.sl.screen_sessions()[0].paused);
    let taken = v.high.platform.inner.frames_taken();
    let mut waited = false;
    v.decode_while(|| {
        if !waited {
            thread::sleep(Duration::from_millis(1500));
            waited = true;
        }
        true
    });
    assert_eq!(
        v.high.platform.inner.frames_taken(),
        taken,
        "no frames while locked"
    );
}

#[test]
fn lock_pauses_frames_and_resumes_without_ask() {
    let v = Viewing::start();
    pauses_on(&v, ScreenLock::Locked);
    let keys_before = (v.high.platform.inner.capture_events().iter())
        .filter(|e| matches!(e, CaptureEvent::Keyframe))
        .count();

    v.high.platform.inner.set_screen_lock(ScreenLock::Unlocked);

    wait_screen(&v.high, "sharer resumed", resumed);
    wait_screen(&v.low, "viewer resumed", resumed);
    let taken = v.high.platform.inner.frames_taken();
    v.decode_while(|| v.high.platform.inner.frames_taken() > taken + 2);
    let keys = (v.high.platform.inner.capture_events().iter())
        .filter(|e| matches!(e, CaptureEvent::Keyframe))
        .count();
    assert!(keys > keys_before, "a keyframe starts the picture again");
    assert!(!v.sh.screen_sessions()[0].paused);
    assert!(!v.sl.screen_sessions()[0].paused);
    assert_eq!(
        v.high.count(|e| matches!(e, Event::AskReceived { .. })),
        0,
        "no new ask"
    );
    assert!(
        screen_events(&v.high)
            .iter()
            .all(|e| !matches!(e, ScreenEvent::Ended { .. }))
    );
}

#[test]
fn unknown_lock_counts_as_locked() {
    let v = Viewing::start();
    pauses_on(&v, ScreenLock::Unknown);
}
