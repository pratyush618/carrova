//! `Screen` lane messages over two linked connections, and codec choice.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../support/mod.rs"]
mod support;

use std::thread;

use carrova_link::{
    LaneKind, PauseReason, ScreenAnswer, ScreenMsg, SessionId, SessionKind, StopReason,
    accept_lane, open_lane, pick_codec, recv_screen, send_screen,
};
use carrova_platform::{Codec, Size};
use serde::Serialize;
use support::{Open, T, linked};

fn every_msg() -> Vec<ScreenMsg> {
    let size = Some(Size { w: 1920, h: 1080 });
    let mut all = vec![
        ScreenMsg::Request {
            kind: SessionKind::View,
            push: false,
            codecs: vec![Codec::H264, Codec::Vp8],
            max_size: size,
        },
        ScreenMsg::Answer(ScreenAnswer::Accept {
            session: SessionId([9; 16]),
            codec: Some(Codec::Vp8),
            codecs: vec![Codec::Vp8],
            max_size: None,
        }),
        ScreenMsg::Resumed,
        ScreenMsg::ControlAsk,
        ScreenMsg::ControlGranted,
        ScreenMsg::ControlTaken,
        ScreenMsg::Keyframe { failed: Some(41) },
        ScreenMsg::Keyframe { failed: None },
        ScreenMsg::Ack { seq: 42 },
        ScreenMsg::Feedback {
            rtt_ms: 12,
            decode_ms: 4,
            dropped: 1,
        },
        ScreenMsg::Leave { pos: (0, 540) },
        ScreenMsg::Heartbeat,
        ScreenMsg::Quality { slow: true },
    ];
    all.extend(
        [
            SessionKind::View,
            SessionKind::Control,
            SessionKind::Kvm,
            SessionKind::Touchpad,
        ]
        .map(|kind| ScreenMsg::Request {
            kind,
            push: true,
            codecs: vec![],
            max_size: None,
        }),
    );
    all.extend(
        [
            ScreenAnswer::Decline,
            ScreenAnswer::Expired,
            ScreenAnswer::Busy,
            ScreenAnswer::Unsupported,
            ScreenAnswer::NeedsSetup,
        ]
        .map(ScreenMsg::Answer),
    );
    all.extend(
        [PauseReason::Locked, PauseReason::Protected].map(|reason| ScreenMsg::Paused { reason }),
    );
    all.extend(
        [
            StopReason::User,
            StopReason::Policy,
            StopReason::Locked,
            StopReason::Protocol,
            StopReason::Unsupported,
            StopReason::OsDenied,
            StopReason::OsEnded,
            StopReason::Quit,
        ]
        .map(|reason| ScreenMsg::Stop { reason }),
    );
    all
}

#[test]
fn every_screen_msg_roundtrips() {
    let (a, b) = linked();
    let sent = every_msg();
    thread::scope(|s| {
        let peer = s.spawn(|| {
            let (kind, _, mut stream) = accept_lane(&b, &Open, T).unwrap();
            assert_eq!(kind, LaneKind::Screen);
            (0..sent.len())
                .map(|_| recv_screen(&mut stream, T).unwrap())
                .collect::<Vec<_>>()
        });
        let mut lane = open_lane(&a, LaneKind::Screen).unwrap();
        for msg in &sent {
            send_screen(&mut lane, msg).unwrap();
        }
        assert_eq!(peer.join().unwrap(), sent);
    });
}

/// Messages a newer peer might send: unknown names, with or without a body.
#[derive(Serialize)]
enum Newer {
    Wormhole,
    Teleport { x: u32, to: String },
    Hologram(Vec<u8>),
}

#[test]
fn unknown_screen_msg_skipped() {
    let (a, b) = linked();
    thread::scope(|s| {
        let peer = s.spawn(|| {
            let (_, _, mut stream) = accept_lane(&b, &Open, T).unwrap();
            [
                recv_screen(&mut stream, T).unwrap(),
                recv_screen(&mut stream, T).unwrap(),
            ]
        });
        let mut lane = open_lane(&a, LaneKind::Screen).unwrap();
        lane.send(&Newer::Wormhole).unwrap();
        send_screen(&mut lane, &ScreenMsg::Heartbeat).unwrap();
        lane.send(&Newer::Teleport {
            x: 1,
            to: "mars".into(),
        })
        .unwrap();
        lane.send(&Newer::Hologram(vec![1, 2])).unwrap();
        send_screen(&mut lane, &ScreenMsg::Ack { seq: 7 }).unwrap();
        assert_eq!(
            peer.join().unwrap(),
            [ScreenMsg::Heartbeat, ScreenMsg::Ack { seq: 7 }]
        );
    });
}

#[test]
fn pick_prefers_h264_when_both_have_it() {
    let both = [Codec::Vp8, Codec::H264];
    assert_eq!(pick_codec(&both, &both), Some(Codec::H264));
    assert_eq!(pick_codec(&[Codec::Vp8], &both), Some(Codec::Vp8));
    assert_eq!(pick_codec(&both, &[Codec::Vp8]), Some(Codec::Vp8));
}

#[test]
fn pick_none_without_common_codec() {
    assert_eq!(pick_codec(&[Codec::H264], &[Codec::Vp8]), None);
    assert_eq!(pick_codec(&[], &[Codec::Vp8]), None);
    assert_eq!(pick_codec(&[Codec::Vp8], &[]), None);
}

/// Wire names a newer peer might add inside known messages.
#[derive(Serialize)]
enum NewerNested {
    Stop {
        reason: &'static str,
    },
    Request {
        kind: &'static str,
        push: bool,
        codecs: Vec<&'static str>,
        max_size: Option<Size>,
    },
    Paused {
        reason: &'static str,
    },
}

/// Send `msg` raw on a fresh `Screen` lane and return what the peer reads.
fn read_back(msg: &NewerNested) -> ScreenMsg {
    let (a, b) = linked();
    thread::scope(|s| {
        let peer = s.spawn(|| {
            let (_, _, mut stream) = accept_lane(&b, &Open, T).unwrap();
            recv_screen(&mut stream, T).unwrap()
        });
        let mut lane = open_lane(&a, LaneKind::Screen).unwrap();
        lane.send(msg).unwrap();
        peer.join().unwrap()
    })
}

#[test]
fn stop_with_unknown_reason_still_stops() {
    let got = read_back(&NewerNested::Stop { reason: "Meteor" });
    assert_eq!(
        got,
        ScreenMsg::Stop {
            reason: StopReason::Unknown
        }
    );
    let got = read_back(&NewerNested::Paused { reason: "Meteor" });
    assert_eq!(
        got,
        ScreenMsg::Paused {
            reason: PauseReason::Unknown
        }
    );
}

#[test]
fn request_with_unknown_codec_keeps_known_ones() {
    let got = read_back(&NewerNested::Request {
        kind: "View",
        push: false,
        codecs: vec!["av1", "vp8"],
        max_size: None,
    });
    let ScreenMsg::Request { codecs, .. } = got else {
        panic!("not a request: {got:?}");
    };
    assert_eq!(codecs, [Codec::Unknown, Codec::Vp8]);
    assert_eq!(pick_codec(&[Codec::Vp8], &codecs), Some(Codec::Vp8));
}

#[test]
fn unknown_session_kind_decodes() {
    let got = read_back(&NewerNested::Request {
        kind: "Hologram",
        push: true,
        codecs: vec![],
        max_size: None,
    });
    assert!(
        matches!(
            got,
            ScreenMsg::Request {
                kind: SessionKind::Unknown,
                push: true,
                ..
            }
        ),
        "{got:?}"
    );
}

#[test]
fn pick_codec_ignores_unknown() {
    let unknown = [Codec::Unknown];
    assert_eq!(pick_codec(&unknown, &unknown), None);
    assert_eq!(
        pick_codec(&[Codec::Unknown, Codec::Vp8], &[Codec::Unknown, Codec::Vp8]),
        Some(Codec::Vp8)
    );
}
