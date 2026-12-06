//! Screen sharing view-models (public API).
#![allow(clippy::unwrap_used)]

use carrova_core::ecosystem::{LinkedPeer, PeerState, Role, ScreenSessionView};
use carrova_crypto::identity::{DeviceId, DeviceKey, Fingerprint};
use carrova_link::{FeatureState, PolicyDoc, SessionKind, StopReason};
use carrova_platform::OsKind;
use carrova_view::screen::{
    EndedTitle, EndedWhy, GreyReason, ScreenAction, ShareNote, device_name, device_screen_action,
    ended_view, screen_sessions_view, share_note,
};

fn device(seed: u8) -> DeviceId {
    DeviceKey::from_bytes(&[seed; 32]).public()
}

fn peer(seed: u8, name: &str) -> LinkedPeer {
    LinkedPeer {
        id: device(seed),
        name: name.into(),
        os: OsKind::Linux,
        state: PeerState::Linked,
        local: PolicyDoc::phone_defaults(),
        remote: None,
        missing: Vec::new(),
        screen_supported: None,
    }
}

fn session(id: u64, seed: u8, role: Role, since_ms: u64) -> ScreenSessionView {
    ScreenSessionView {
        id: serde_json::from_value(id.into()).unwrap(),
        device: device(seed),
        role,
        kind: SessionKind::View,
        since_ms,
        paused: false,
    }
}

#[test]
fn share_bar_timer_format() {
    let peers = [peer(1, "Desk PC"), peer(2, "Pixel 8")];
    let now = 10_000_000;
    let view = |ms: u64| {
        let sessions = [session(7, 1, Role::Sharer, now - ms)];
        screen_sessions_view(&sessions, &peers, OsKind::Linux, now)
            .sharing
            .unwrap()
    };
    assert_eq!(view(0).elapsed, "00:00");
    assert_eq!(view(42_900).elapsed, "00:42");
    assert_eq!(view(12 * 60_000 + 5_000).elapsed, "12:05");
    assert_eq!(view(3_600_000 + 61_000).elapsed, "1:01:01");
    let bar = view(1_000);
    assert_eq!(bar.peer_name, "Desk PC");
    assert!(!bar.paused);
    assert_eq!(bar.note, ShareNote::EverythingVisible);
    // A clock behind the session's start shows zero, not a wrap.
    let sessions = [session(7, 1, Role::Sharer, now + 5_000)];
    let bar = screen_sessions_view(&sessions, &peers, OsKind::Linux, now)
        .sharing
        .unwrap();
    assert_eq!(bar.elapsed, "00:00");
}

#[test]
fn viewers_listed_and_sharer_kept_apart() {
    let peers = [peer(1, "Desk PC"), peer(2, "Pixel 8")];
    let sessions = [
        session(1, 2, Role::Viewer, 0),
        session(2, 1, Role::Sharer, 0),
    ];
    let view = screen_sessions_view(&sessions, &peers, OsKind::Android, 0);
    assert_eq!(view.sharing.unwrap().peer_name, "Desk PC");
    assert_eq!(view.viewing.len(), 1);
    assert_eq!(view.viewing[0].peer_name, "Pixel 8");
    assert!(
        screen_sessions_view(&[], &peers, OsKind::Linux, 0)
            .sharing
            .is_none()
    );
}

#[test]
fn unknown_device_is_named_by_fingerprint() {
    assert_eq!(
        device_name(&[], &device(9)),
        Fingerprint::of(&device(9)).to_string()
    );
}

#[test]
fn view_when_target_allows() {
    for state in [FeatureState::Ask, FeatureState::On] {
        assert_eq!(
            device_screen_action(state, true, OsKind::Android),
            ScreenAction::View
        );
    }
}

#[test]
fn greyed_when_target_never() {
    assert_eq!(
        device_screen_action(FeatureState::Off, true, OsKind::Linux),
        ScreenAction::Greyed {
            reason: GreyReason::Never
        }
    );
}

#[test]
fn greyed_when_peer_too_old() {
    // An older Carrova reads `screen` as off too: the update is the reason.
    for state in [FeatureState::Off, FeatureState::Ask] {
        assert_eq!(
            device_screen_action(state, false, OsKind::Linux),
            ScreenAction::Greyed {
                reason: GreyReason::NeedsUpdate
            }
        );
    }
}

#[test]
fn greyed_when_peer_cannot_share_yet() {
    for os in [OsKind::Windows, OsKind::MacOs] {
        assert_eq!(
            device_screen_action(FeatureState::Ask, true, os),
            ScreenAction::Greyed {
                reason: GreyReason::CantShare
            }
        );
    }
}

#[test]
fn linux_note_says_everything_visible() {
    assert_eq!(share_note(OsKind::Linux), ShareNote::EverythingVisible);
    for os in [OsKind::Windows, OsKind::MacOs, OsKind::Android] {
        assert_eq!(share_note(os), ShareNote::Protected, "{os:?}");
    }
}

#[test]
fn ended_summary_text_keys() {
    let shared = ended_view("Desk PC", Role::Sharer, 12 * 60, StopReason::User);
    assert_eq!(shared.peer_name, "Desk PC");
    assert_eq!(shared.title_key, EndedTitle::StoppedViewing);
    assert_eq!(shared.why_key, EndedWhy::Stopped);
    assert_eq!(shared.minutes, 12);

    let seen = ended_view("Pixel 8", Role::Viewer, 61, StopReason::Locked);
    assert_eq!(seen.title_key, EndedTitle::StoppedShowing);
    assert_eq!(seen.why_key, EndedWhy::Locked);
    assert_eq!(seen.minutes, 2, "started minutes count");

    let whys = [
        (StopReason::Quit, EndedWhy::Stopped),
        (StopReason::Policy, EndedWhy::Policy),
        (StopReason::OsDenied, EndedWhy::System),
        (StopReason::OsEnded, EndedWhy::System),
        (StopReason::Protocol, EndedWhy::Failed),
        (StopReason::Unsupported, EndedWhy::Failed),
        (StopReason::Unknown, EndedWhy::Failed),
    ];
    for (reason, why) in whys {
        assert_eq!(
            ended_view("x", Role::Viewer, 0, reason).why_key,
            why,
            "{reason:?}"
        );
    }
    let json = serde_json::to_value(&shared).unwrap();
    assert_eq!(json["title_key"], "stopped_viewing");
    assert_eq!(json["why_key"], "stopped");
}
