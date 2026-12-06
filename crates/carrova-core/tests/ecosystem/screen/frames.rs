//! Frames of a live view between two supervisors: config first, credits
//! (at most two frames unanswered), the viewer's answers and keyframe
//! asks, and the sharer's rate control.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use carrova_core::CoreError;
use carrova_core::ecosystem::{
    FrameOutcome, FrameSink, Role, ScreenEvent, ScreenSessionId, Supervisor,
};
use carrova_link::{FeatureState, StopReason};
use carrova_platform::fake::CaptureEvent;
use carrova_platform::{Codec, Size, VideoConfig};

use super::sessions::{
    doc, is_live, screen_events, screens, sharer, wait_ended, wait_heard, wait_screen,
};
use crate::supervisor::device::{Device, pair, wait_until};

/// What the viewer's front-end was handed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seen {
    Config(VideoConfig),
    Frame { seq: u64, key: bool },
}

/// A front-end that records what it is handed (and decodes nothing by
/// itself: tests answer through [`Supervisor::frame_done`]).
#[derive(Debug, Default)]
pub(super) struct Recorder(Mutex<Vec<Seen>>);

impl Recorder {
    fn seen(&self) -> Vec<Seen> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn frames(&self) -> Vec<(u64, bool)> {
        (self.seen().into_iter())
            .filter_map(|s| match s {
                Seen::Frame { seq, key } => Some((seq, key)),
                Seen::Config(_) => None,
            })
            .collect()
    }

    fn wait_frames(&self, n: usize) -> Vec<(u64, bool)> {
        wait_until("frames", || self.frames().len() >= n);
        self.frames()
    }

    fn push(&self, seen: Seen) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(seen);
    }
}

impl FrameSink for Recorder {
    fn config(&self, _id: ScreenSessionId, config: &VideoConfig) {
        self.push(Seen::Config(config.clone()));
    }

    fn frame(&self, _id: ScreenSessionId, seq: u64, key: bool, _pts_us: u64, data: &[u8]) {
        assert!(!data.is_empty());
        self.push(Seen::Frame { seq, key });
    }
}

/// Low views high's screen ("Always allow viewing": no ask); low's
/// front-end is `sink`.
pub(super) struct Viewing {
    pub(super) low: Device,
    pub(super) high: Device,
    pub(super) sl: Supervisor,
    pub(super) sh: Supervisor,
    pub(super) sink: Arc<Recorder>,
    id: ScreenSessionId,
}

impl Viewing {
    pub(super) fn start() -> Self {
        let (low, high, _) = pair(&doc(FeatureState::Ask));
        high.set_policy(&low.id, &doc(FeatureState::On));
        sharer(&high);
        let sink = Arc::new(Recorder::default());
        let sl = low.start_with_frames(screens(), sink.clone());
        let sh = high.start(screens());
        low.sees(&high, &sh);
        high.sees(&low, &sl);
        wait_heard(&sl, &high.id, FeatureState::On);
        wait_heard(&sh, &low.id, FeatureState::Ask);
        let id = sl.view_screen(&high.id).unwrap();
        wait_screen(&low, "low views", is_live(Role::Viewer));
        Self {
            low,
            high,
            sl,
            sh,
            sink,
            id,
        }
    }

    fn done(&self, seq: u64, outcome: FrameOutcome) {
        self.sl.frame_done(self.id, seq, outcome).unwrap();
    }

    /// Decode every frame as it comes until `done`.
    pub(super) fn decode_while(&self, mut done: impl FnMut() -> bool) {
        let mut decoded = 0;
        wait_until("decoded frames", || {
            let frames = self.sink.frames();
            for &(seq, _) in &frames[decoded..] {
                self.done(seq, FrameOutcome::Decoded { decode_ms: 1 });
            }
            decoded = frames.len();
            done()
        });
    }

    /// Decode every frame as it comes until `n` arrived.
    fn decode(&self, n: usize) -> Vec<(u64, bool)> {
        self.decode_while(|| self.sink.frames().len() >= n);
        self.sink.frames()
    }

    fn keyframes_asked(&self) -> usize {
        let events = self.high.platform.inner.capture_events();
        events
            .iter()
            .filter(|e| matches!(e, CaptureEvent::Keyframe))
            .count()
    }
}

#[test]
fn frames_reach_sink_in_order() {
    let v = Viewing::start();

    let frames = v.decode(6);

    let seqs: Vec<u64> = frames.iter().map(|&(seq, _)| seq).collect();
    let expected: Vec<u64> = (1..=seqs.len() as u64).collect();
    assert_eq!(seqs, expected);
    assert!(frames[0].1, "the first frame is a key");
}

#[test]
fn config_precedes_first_frame() {
    let v = Viewing::start();
    v.sink.wait_frames(1);

    let full = Size { w: 1920, h: 1080 };
    assert_eq!(
        v.sink.seen()[0],
        Seen::Config(VideoConfig {
            codec: Codec::Vp8,
            size: full,
            description: None,
        })
    );
    wait_screen(
        &v.low,
        "the size",
        |e| matches!(e, ScreenEvent::Resized { id, size } if *id == v.id && *size == full),
    );
}

#[test]
fn size_change_sends_new_config() {
    let v = Viewing::start();
    v.decode(2);
    let rotated = Size { w: 1080, h: 1920 };
    let is_rotated = |s: &Seen| matches!(s, Seen::Config(c) if c.size == rotated);

    v.high.platform.inner.resize_capture(rotated);
    v.decode_while(|| {
        let seen = v.sink.seen();
        seen.iter()
            .position(is_rotated)
            .is_some_and(|at| at + 1 < seen.len())
    });

    let seen = v.sink.seen();
    let at = seen.iter().position(is_rotated).unwrap();
    assert!(
        matches!(seen[at + 1], Seen::Frame { key: true, .. }),
        "{:?}",
        &seen[at..]
    );
    wait_screen(
        &v.low,
        "the new size",
        |e| matches!(e, ScreenEvent::Resized { size, .. } if *size == rotated),
    );
}

#[test]
fn stalled_viewer_holds_two_frames() {
    let v = Viewing::start();
    v.sink.wait_frames(2);

    thread::sleep(Duration::from_secs(1));

    assert_eq!(v.high.platform.inner.frames_taken(), 2);
    assert_eq!(v.sink.frames().len(), 2);
    // A full backlog lowers the quality.
    wait_screen(&v.high, "slow", |e| {
        matches!(e, ScreenEvent::Quality { slow: true, .. })
    });
    // The viewer's banner ("Lower quality · slow network") hears it too.
    wait_screen(&v.low, "viewer told slow", |e| {
        matches!(e, ScreenEvent::Quality { slow: true, .. })
    });
    let targets = v.high.platform.inner.capture_events();
    assert!(
        targets
            .iter()
            .any(|e| matches!(e, CaptureEvent::Target(t) if t.bitrate_kbps == 2000)),
        "{targets:?}"
    );
}

#[test]
fn failed_decode_releases_credit_and_forces_keyframe() {
    let v = Viewing::start();
    v.sink.wait_frames(2);

    v.done(1, FrameOutcome::Failed);

    let frames = v.sink.wait_frames(3);
    assert_eq!(frames[2], (3, true), "the next frame is a key");
    assert_eq!(v.keyframes_asked(), 1);
}

#[test]
fn discarded_frames_are_acked() {
    let v = Viewing::start();
    v.sink.wait_frames(2);

    v.done(
        1,
        FrameOutcome::Discarded {
            awaiting_key: false,
        },
    );
    v.done(
        2,
        FrameOutcome::Discarded {
            awaiting_key: false,
        },
    );

    v.sink.wait_frames(4);
    assert_eq!(v.keyframes_asked(), 0);
}

#[test]
fn keyframe_requests_limited_to_one_per_second() {
    let v = Viewing::start();
    v.sink.wait_frames(2);

    v.done(1, FrameOutcome::Failed);
    v.sink.wait_frames(3);
    v.done(2, FrameOutcome::Failed);
    v.sink.wait_frames(4);
    v.done(3, FrameOutcome::Discarded { awaiting_key: true });
    v.sink.wait_frames(5);

    assert_eq!(v.keyframes_asked(), 1, "credits came back, one key asked");
}

#[test]
fn unknown_frames_and_sessions() {
    let v = Viewing::start();
    v.sink.wait_frames(1);

    // A frame never sent, or answered twice: nothing to do.
    v.done(99, FrameOutcome::Decoded { decode_ms: 1 });
    v.done(1, FrameOutcome::Decoded { decode_ms: 1 });
    v.done(1, FrameOutcome::Decoded { decode_ms: 1 });

    v.sl.stop_screen(v.id).unwrap();
    wait_ended(&v.low);
    let late = v.sl.frame_done(v.id, 2, FrameOutcome::Failed);
    assert!(matches!(late, Err(CoreError::ScreenEnded)), "{late:?}");
}

#[test]
fn os_ended_capture_stops_session() {
    let v = Viewing::start();
    v.sink.wait_frames(1);

    v.high.platform.inner.end_capture();
    // Credits must come back for the sharer to pull again.
    v.decode_while(|| {
        screen_events(&v.high)
            .iter()
            .any(|e| matches!(e, ScreenEvent::Ended { .. }))
    });

    assert_eq!(wait_ended(&v.high), StopReason::OsEnded);
    assert_eq!(wait_ended(&v.low), StopReason::OsEnded);
}

#[test]
fn stop_from_notification_ends_session() {
    let v = Viewing::start();
    v.sink.wait_frames(1);
    // The OS surface (Android's notification) names the viewer.
    assert_eq!(v.high.platform.inner.capture_peer().as_deref(), Some("Low"));

    v.high.platform.inner.stop_capture_by_user();
    v.decode_while(|| {
        screen_events(&v.high)
            .iter()
            .any(|e| matches!(e, ScreenEvent::Ended { .. }))
    });

    // As the in-app Stop: the user ended it, on both sides.
    assert_eq!(wait_ended(&v.high), StopReason::User);
    assert_eq!(wait_ended(&v.low), StopReason::User);
}

#[test]
fn decodable_codecs_reach_the_request() {
    let (low, high, _) = pair(&doc(FeatureState::Ask));
    high.set_policy(&low.id, &doc(FeatureState::On));
    high.platform.inner.set_screen_encoders(vec![Codec::H264]);
    let (sl, sh) = (low.start(screens()), high.start(screens()));
    low.sees(&high, &sh);
    high.sees(&low, &sl);
    wait_heard(&sl, &high.id, FeatureState::On);

    let vp8_only = sl.view_screen(&high.id);
    assert!(
        matches!(vp8_only, Err(CoreError::ScreenUnavailable)),
        "{vp8_only:?}"
    );

    sl.set_decodable_codecs(vec![Codec::H264, Codec::Vp8]);
    sl.view_screen(&high.id).unwrap();
    let live = wait_screen(&low, "low views", is_live(Role::Viewer));
    assert!(matches!(
        live,
        ScreenEvent::Live {
            codec: Codec::H264,
            ..
        }
    ));
    assert!(
        screen_events(&low)
            .iter()
            .all(|e| !matches!(e, ScreenEvent::Ended { .. }))
    );
}
