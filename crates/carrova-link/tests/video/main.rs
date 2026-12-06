//! `Video` lane: config and frames over two linked connections, the frame
//! size limit, and the sharer's in-flight credits.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../support/mod.rs"]
mod support;

use std::thread;
use std::time::{Duration, Instant};

use carrova_link::{
    Credits, FrameHeader, LaneKind, LinkError, MAX_VIDEO_FRAME, SessionId, VideoItem, accept_lane,
    open_lane_for, recv_video, send_config, send_frame,
};
use carrova_platform::{Codec, EncodedFrame, Size, VideoConfig};
use serde::Serialize;
use support::{Open, T, linked};

const SESSION: SessionId = SessionId([3; 16]);

fn config() -> VideoConfig {
    VideoConfig {
        codec: Codec::Vp8,
        size: Size { w: 1280, h: 720 },
        description: None,
    }
}

fn frame(key: bool, pts_us: u64, len: usize) -> EncodedFrame {
    EncodedFrame {
        key,
        pts_us,
        data: (0..len).map(|i| (i % 251) as u8).collect(),
    }
}

#[test]
fn config_then_frames_roundtrip() {
    let (a, b) = linked();
    let frames = [
        frame(true, 0, 300_000),
        frame(false, 33_333, 1),
        frame(false, 66_666, 4096),
    ];
    thread::scope(|s| {
        let peer = s.spawn(|| {
            let (kind, session, mut stream) = accept_lane(&b, &Open, T).unwrap();
            assert_eq!((kind, session), (LaneKind::Video, Some(SESSION)));
            (0..=frames.len())
                .map(|_| recv_video(&mut stream, T).unwrap())
                .collect::<Vec<_>>()
        });
        let mut lane = open_lane_for(&a, LaneKind::Video, SESSION).unwrap();
        send_config(&mut lane, &config()).unwrap();
        for (seq, f) in (1..).zip(&frames) {
            send_frame(&mut lane, seq, f).unwrap();
        }
        let got = peer.join().unwrap();
        assert!(matches!(&got[0], VideoItem::Config(c) if *c == config()));
        for ((seq, sent), item) in (1..).zip(&frames).zip(&got[1..]) {
            let VideoItem::Frame(header, bytes) = item else {
                panic!("frame {seq} arrived as {item:?}");
            };
            let want = FrameHeader {
                seq,
                pts_us: sent.pts_us,
                key: sent.key,
                len: u32::try_from(sent.data.len()).unwrap(),
            };
            assert_eq!(*header, want);
            assert!(*bytes == sent.data, "frame {seq} bytes differ");
        }
    });
}

/// The wire shape of a frame header, as a peer could send it with any `len`.
#[derive(Serialize)]
enum RawVideo {
    Frame(FrameHeader),
}

#[test]
fn frame_over_4mib_refused_before_body() {
    let max = usize::try_from(MAX_VIDEO_FRAME).unwrap();
    let (a, b) = linked();
    thread::scope(|s| {
        let peer = s.spawn(|| accept_lane(&b, &Open, T).unwrap().2);
        let mut lane = open_lane_for(&a, LaneKind::Video, SESSION).unwrap();
        // The sender refuses to send one.
        let big = frame(true, 0, max + 1);
        assert!(matches!(
            send_frame(&mut lane, 1, &big),
            Err(LinkError::TooBig { .. })
        ));
        // A peer that sends the header anyway: refused without waiting for the body.
        lane.send(&RawVideo::Frame(FrameHeader {
            seq: 1,
            pts_us: 0,
            key: true,
            len: MAX_VIDEO_FRAME + 1,
        }))
        .unwrap();
        let mut stream = peer.join().unwrap();
        let start = Instant::now();
        let got = recv_video(&mut stream, T);
        assert!(
            matches!(got, Err(LinkError::TooBig { len, max: m }) if len == max + 1 && m == max),
            "{got:?}"
        );
        assert!(start.elapsed() < Duration::from_secs(2));
    });
}

#[test]
fn credits_cap_two_in_flight() {
    let mut credits = Credits::new(2);
    assert!(credits.try_take(1));
    assert!(credits.try_take(2));
    assert!(!credits.try_take(3), "a third frame waits");
    assert_eq!(credits.in_flight(), 2);
    assert!(credits.answer(1));
    assert!(credits.try_take(3));
    assert_eq!(credits.in_flight(), 2);
}

#[test]
fn credit_released_by_ack_or_keyframe_failure() {
    let mut credits = Credits::new(2);
    assert!(credits.try_take(10));
    assert!(credits.try_take(11));
    // `Ack { seq: 10 }` and `Keyframe { failed: Some(11) }` both answer a frame.
    assert!(credits.answer(10));
    assert!(credits.answer(11));
    assert_eq!(credits.in_flight(), 0);
}

#[test]
fn duplicate_answer_ignored() {
    let mut credits = Credits::new(2);
    assert!(credits.try_take(5));
    assert!(credits.answer(5));
    assert!(!credits.answer(5), "duplicate");
    assert!(!credits.answer(99), "never sent");
    assert!(credits.try_take(6));
    assert!(!credits.try_take(6), "same seq twice is one frame");
    assert_eq!(credits.in_flight(), 1);
}
