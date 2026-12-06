//! Which screen events open or close which window, and the viewer labels.

use carrova_core::ecosystem::ScreenSessionId;
use carrova_crypto::identity::DeviceId;

use super::{WindowChange, screen_event, viewer_label, viewer_session, window_change};

/// RFC 8032 test 1's public key: a valid device id.
const DEVICE: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

fn id(n: u64) -> ScreenSessionId {
    serde_json::from_value(serde_json::json!(n)).unwrap()
}

fn payload(screen: &str) -> String {
    format!(r#"{{"kind":"engine","session":"link","event":{{"event":"screen_session",{screen}}}}}"#)
}

fn live(role: &str) -> String {
    payload(&format!(
        r#""kind":"live","id":7,"device":"{DEVICE}","role":"{role}","codec":"vp8","size":null"#
    ))
}

fn ended(role: &str) -> String {
    payload(&format!(
        r#""kind":"ended","id":7,"device":"{DEVICE}","role":"{role}","seconds":42,"reason":"User""#
    ))
}

fn change(payload: &str) -> Option<WindowChange> {
    window_change(&screen_event(payload).unwrap())
}

#[test]
fn live_viewer_opens_its_window() {
    assert_eq!(
        change(&live("viewer")),
        Some(WindowChange::OpenViewer(id(7)))
    );
}

#[test]
fn live_sharer_opens_the_share_bar_and_its_end_closes_it() {
    let device: DeviceId = DEVICE.parse().unwrap();
    assert_eq!(
        change(&live("sharer")),
        Some(WindowChange::OpenShareBar(device))
    );
    assert_eq!(change(&ended("sharer")), Some(WindowChange::CloseShareBar));
}

#[test]
fn other_events_change_no_window() {
    // The viewer window closes itself at its session's end.
    assert_eq!(change(&ended("viewer")), None);
    assert_eq!(change(&payload(r#""kind":"resumed","id":7"#)), None);
    let link_up = format!(
        r#"{{"kind":"engine","session":"link","event":{{"event":"link_up","device":"{DEVICE}"}}}}"#
    );
    assert!(screen_event(&link_up).is_none());
    assert!(screen_event("not json").is_none());
}

#[test]
fn viewer_labels_carry_the_session_id() {
    assert_eq!(viewer_label(id(42)), "viewer-42");
    assert_eq!(viewer_session("viewer-42"), Some(id(42)));
    for other in [
        "main",
        "sharebar",
        "call",
        "viewer-",
        "viewer-x1",
        "viewer--1",
    ] {
        assert_eq!(viewer_session(other), None, "{other}");
    }
}
