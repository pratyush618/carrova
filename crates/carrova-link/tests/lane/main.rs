//! Lane protocol and ping over two linked connections (public API).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../support/mod.rs"]
mod support;

use std::sync::Mutex;
use std::thread;

use carrova_link::{
    LaneGate, LaneKind, LaneReply, LinkError, PRIORITY_INPUT, PRIORITY_SCREEN, PRIORITY_VIDEO,
    RefuseReason, SessionId, accept_lane, open_lane, open_lane_for, ping, serve_ping,
};
use serde::Serialize;
use support::{Open, T, linked};

struct Gate(Result<(), RefuseReason>);

impl LaneGate for Gate {
    fn admit(&self, _: LaneKind, _: Option<SessionId>) -> Result<(), RefuseReason> {
        self.0
    }
}

/// Admits every lane and records what it was asked about.
#[derive(Default)]
struct Seen(Mutex<Vec<(LaneKind, Option<SessionId>)>>);

impl LaneGate for Seen {
    fn admit(&self, kind: LaneKind, session: Option<SessionId>) -> Result<(), RefuseReason> {
        self.0.lock().unwrap().push((kind, session));
        Ok(())
    }
}

/// A `LaneOpen` with a `session` field of any shape.
#[derive(Serialize)]
struct RawSessionOpen<S> {
    kind: &'static str,
    version: u16,
    session: S,
}

/// A `LaneOpen` as a newer peer might send it: any kind, any version.
#[derive(Serialize)]
struct RawOpen<V> {
    kind: &'static str,
    version: V,
}

/// The wire names are the protocol: renaming a variant breaks old peers.
#[test]
fn lane_kind_wire_names_are_pinned() {
    for (kind, name) in [
        (LaneKind::Policy, "Policy"),
        (LaneKind::Clipboard, "Clipboard"),
        (LaneKind::File, "File"),
        (LaneKind::Handoff, "Handoff"),
        (LaneKind::Ring, "Ring"),
        (LaneKind::Ping, "Ping"),
    ] {
        assert_eq!(serde_json::to_string(&kind).unwrap(), format!("\"{name}\""));
    }
}

/// The Phase 2 lanes keep their wire names and open over a real link.
#[test]
fn new_lane_kinds_roundtrip() {
    let (a, b) = linked();
    for (kind, name) in [
        (LaneKind::Notify, "Notify"),
        (LaneKind::Messages, "Messages"),
        (LaneKind::Calls, "Calls"),
        (LaneKind::Screen, "Screen"),
        (LaneKind::Video, "Video"),
        (LaneKind::Input, "Input"),
    ] {
        assert_eq!(serde_json::to_string(&kind).unwrap(), format!("\"{name}\""));
        thread::scope(|s| {
            let server = s.spawn(|| accept_lane(&b, &Open, T).unwrap().0);
            open_lane(&a, kind).unwrap();
            assert_eq!(server.join().unwrap(), kind);
        });
    }
}

/// Both ends of a lane send at its kind's priority: input first, then
/// session control, then video, then everything else.
#[test]
fn lane_priority_follows_kind() {
    let (a, b) = linked();
    let session = SessionId([1; 16]);
    for (kind, priority) in [
        (LaneKind::Input, PRIORITY_INPUT),
        (LaneKind::Screen, PRIORITY_SCREEN),
        (LaneKind::Video, PRIORITY_VIDEO),
        (LaneKind::File, 0),
        (LaneKind::Clipboard, 0),
    ] {
        thread::scope(|s| {
            let server = s.spawn(|| accept_lane(&b, &Open, T).unwrap().2);
            let opened = open_lane_for(&a, kind, session).unwrap();
            let accepted = server.join().unwrap();
            assert_eq!(opened.priority().unwrap(), priority, "{kind:?}");
            assert_eq!(accepted.priority().unwrap(), priority, "{kind:?}");
        });
    }
    const { assert!(PRIORITY_INPUT > PRIORITY_SCREEN && PRIORITY_SCREEN > PRIORITY_VIDEO) };
    const { assert!(PRIORITY_VIDEO > 0) };
}

#[test]
fn ping_roundtrip() {
    let (a, b) = linked();
    thread::scope(|s| {
        let server = s.spawn(|| {
            let (kind, _, stream) = accept_lane(&b, &Open, T).unwrap();
            assert_eq!(kind, LaneKind::Ping);
            serve_ping(stream).unwrap();
        });
        assert!(ping(&a).unwrap() < T);
        server.join().unwrap();
    });
}

/// Send `open` raw and return the acceptor's reply.
fn raw_reply<V: Serialize>(conn: &carrova_transport::Connection, open: &RawOpen<V>) -> LaneReply {
    let mut raw = conn.open_stream().unwrap();
    raw.send(open).unwrap();
    raw.recv(T).unwrap()
}

#[test]
fn unknown_lane_refused_connection_survives() {
    let (a, b) = linked();
    thread::scope(|s| {
        let server = s.spawn(|| {
            for _ in 0..5 {
                let refused = accept_lane(&b, &Open, T).map(|(k, _, _)| k);
                assert!(matches!(
                    refused,
                    Err(LinkError::Refused(RefuseReason::Unknown))
                ));
            }
            serve_ping(accept_lane(&b, &Open, T).unwrap().2).unwrap();
        });
        let unknown = LaneReply::Refused(RefuseReason::Unknown);
        assert_eq!(
            raw_reply(
                &a,
                &RawOpen {
                    kind: "Teleport",
                    version: 1
                }
            ),
            unknown
        );
        assert_eq!(
            raw_reply(
                &a,
                &RawOpen {
                    kind: "Ping",
                    version: 99
                }
            ),
            unknown
        );
        // Versions beyond u16, or not a number at all, are still a version mismatch.
        assert_eq!(
            raw_reply(
                &a,
                &RawOpen {
                    kind: "Ping",
                    version: 70_000_u32
                }
            ),
            unknown
        );
        assert_eq!(
            raw_reply(
                &a,
                &RawOpen {
                    kind: "Ping",
                    version: "one"
                }
            ),
            unknown
        );
        assert_eq!(
            raw_reply(
                &a,
                &RawOpen {
                    kind: "Ping",
                    version: -1
                }
            ),
            unknown
        );
        ping(&a).unwrap();
        server.join().unwrap();
    });
}

#[test]
fn silent_opener_is_dropped_within_the_accept_timeout() {
    let (a, b) = linked();
    let _silent = a.open_stream().unwrap();
    let start = std::time::Instant::now();
    let got = accept_lane(&b, &Open, std::time::Duration::from_millis(500)).map(|(k, _, _)| k);
    assert!(matches!(got, Err(LinkError::Transport(_))));
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
}

#[test]
fn gate_refusal_reaches_opener() {
    let (a, b) = linked();
    thread::scope(|s| {
        let server = s.spawn(|| {
            let gate = Gate(Err(RefuseReason::NotAllowed));
            let got = accept_lane(&b, &gate, T).map(|(k, _, _)| k);
            assert!(matches!(
                got,
                Err(LinkError::Refused(RefuseReason::NotAllowed))
            ));
        });
        let got = open_lane(&a, LaneKind::Clipboard).map(|_| ());
        assert!(matches!(
            got,
            Err(LinkError::Refused(RefuseReason::NotAllowed))
        ));
        server.join().unwrap();
    });
}

#[test]
fn session_roundtrips_to_gate() {
    let (a, b) = linked();
    let session = SessionId([7; 16]);
    let gate = Seen::default();
    thread::scope(|s| {
        let server = s.spawn(|| accept_lane(&b, &gate, T).unwrap().1);
        open_lane_for(&a, LaneKind::Video, session).unwrap();
        assert_eq!(server.join().unwrap(), Some(session));
    });
    assert_eq!(*gate.0.lock().unwrap(), [(LaneKind::Video, Some(session))]);
}

#[test]
fn open_without_session_reads_none() {
    let (a, b) = linked();
    let gate = Seen::default();
    thread::scope(|s| {
        let server = s.spawn(|| accept_lane(&b, &gate, T).unwrap().1);
        open_lane(&a, LaneKind::Screen).unwrap();
        assert_eq!(server.join().unwrap(), None);
    });
    assert_eq!(*gate.0.lock().unwrap(), [(LaneKind::Screen, None)]);
}

/// A Phase 2 peer's `LaneOpen` has no `session` field at all.
#[test]
fn older_open_without_field_accepted() {
    let (a, b) = linked();
    thread::scope(|s| {
        let server = s.spawn(|| {
            let (kind, session, _) = accept_lane(&b, &Open, T).unwrap();
            (kind, session)
        });
        let old = RawOpen {
            kind: "Clipboard",
            version: 1,
        };
        assert_eq!(raw_reply(&a, &old), LaneReply::Accepted);
        assert_eq!(server.join().unwrap(), (LaneKind::Clipboard, None));
    });
}

#[test]
fn malformed_session_refused_unknown() {
    let (a, b) = linked();
    thread::scope(|s| {
        let server = s.spawn(|| {
            for _ in 0..4 {
                let got = accept_lane(&b, &Open, T).map(|(k, _, _)| k);
                assert!(matches!(
                    got,
                    Err(LinkError::Refused(RefuseReason::Unknown))
                ));
            }
            serve_ping(accept_lane(&b, &Open, T).unwrap().2).unwrap();
        });
        let unknown = LaneReply::Refused(RefuseReason::Unknown);
        assert_eq!(raw_reply_any(&a, &open("seven")), unknown);
        assert_eq!(raw_reply_any(&a, &open(vec![7_u8; 15])), unknown);
        let short = ciborium::Value::Bytes(vec![7; 15]);
        assert_eq!(raw_reply_any(&a, &open(short)), unknown);
        assert_eq!(raw_reply_any(&a, &open(vec![300_u16; 16])), unknown);
        ping(&a).unwrap();
        server.join().unwrap();
    });
}

#[test]
fn session_id_is_a_byte_string() {
    let mut out = Vec::new();
    ciborium::into_writer(&SessionId([7; 16]), &mut out).unwrap();
    let value: ciborium::Value = ciborium::from_reader(out.as_slice()).unwrap();
    assert_eq!(value.as_bytes().map(Vec::len), Some(16), "{value:?}");
    let back: SessionId = ciborium::from_reader(out.as_slice()).unwrap();
    assert_eq!(back, SessionId([7; 16]));
}

#[test]
fn session_id_debug_hides_bytes() {
    let shown = format!("{:?}", SessionId([0xAB; 16]));
    assert_eq!(shown, "SessionId(..)");
}

/// A `Video` lane open carrying `session` as given.
fn open<S>(session: S) -> RawSessionOpen<S> {
    RawSessionOpen {
        kind: "Video",
        version: 1,
        session,
    }
}

/// Send any first frame raw and return the acceptor's reply.
fn raw_reply_any(conn: &carrova_transport::Connection, open: &impl Serialize) -> LaneReply {
    let mut raw = conn.open_stream().unwrap();
    raw.send(open).unwrap();
    raw.recv(T).unwrap()
}
