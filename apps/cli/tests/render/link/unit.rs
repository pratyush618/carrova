use carrova_core::ecosystem::{PeerState, Role, ScreenSessionView};
use carrova_crypto::identity::DeviceKey;
use carrova_link::SessionKind;
use carrova_platform::OsKind;
use carrova_view::ecosystem::LinkedDeviceView;
use carrova_view::screen::ScreenAction;

use super::*;

const NOW_MS: u64 = 1_700_000_000_000;

fn session(role: Role, secs: u64, paused: bool) -> ScreenSessionView {
    let id = serde_json::from_value(serde_json::json!(1)).unwrap();
    ScreenSessionView {
        id,
        device: DeviceKey::generate().unwrap().public(),
        role,
        kind: SessionKind::View,
        since_ms: NOW_MS - secs * 1000,
        paused,
    }
}

fn row(name: &str, screen: Vec<ScreenSessionView>) -> StatusRow {
    StatusRow {
        device: LinkedDeviceView {
            id: "00".into(),
            name: name.into(),
            os: OsKind::Linux,
            fingerprint: "7F3A·19C2".into(),
            state: PeerState::Linked,
            features: Vec::new(),
            missing: Vec::new(),
            screen: ScreenAction::View,
        },
        ping_ms: None,
        screen,
    }
}

#[test]
fn link_status_lists_sessions() {
    let rows = [
        row("Desktop PC", vec![session(Role::Viewer, 4 * 60 + 5, false)]),
        row("Laptop", vec![session(Role::Sharer, 3600 + 120, true)]),
        row("Phone", Vec::new()),
    ];
    let mut out = Vec::new();

    status(&mut out, &rows, NOW_MS).unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "7F3A·19C2  Desktop PC  Linux  linked\n\
         \x20 screen: viewing Desktop PC 4m\n\
         7F3A·19C2  Laptop  Linux  linked\n\
         \x20 screen: Laptop is viewing this screen 1h 2m (paused)\n\
         7F3A·19C2  Phone  Linux  linked\n"
    );
}

#[test]
fn spans_round_down() {
    assert_eq!(span(0), "0s");
    assert_eq!(span(59), "59s");
    assert_eq!(span(60), "1m");
    assert_eq!(span(3599), "59m");
    assert_eq!(span(7260), "2h 1m");
}
