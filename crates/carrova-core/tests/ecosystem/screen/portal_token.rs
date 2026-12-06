//! The portal restore token (`<state>/screen/portal-token`, `600`): saved
//! after a capture starts while some device may always view, handed to
//! the next capture, deleted once no device may always view; never in an
//! error report.

use std::path::PathBuf;

use carrova_core::ecosystem::{Answer, Role, ScreenEvent};
use carrova_link::{Feature, FeatureState};
use carrova_platform::{PermissionModel, Platform};
use carrova_report::{ErrorReport, ReportContext};

use super::frames::Viewing;
use super::sessions::{asked, is_live, screen_events, wait_ended, wait_screen};
use crate::supervisor::device::{Device, wait_until};

fn token_file(d: &Device) -> PathBuf {
    d.platform.state_dir().unwrap().join("screen/portal-token")
}

fn token(d: &Device) -> Option<String> {
    std::fs::read_to_string(token_file(d)).ok()
}

/// A view of high (low "Always allow viewing") ran: its token is saved.
fn saved() -> Viewing {
    let v = Viewing::start();
    wait_until("token saved", || token(&v.high).is_some());
    v
}

#[test]
fn token_saved_0600_and_reused() {
    let v = saved();
    assert_eq!(token(&v.high).as_deref(), Some("fake-restore-token"));
    let mode = v.high.platform.metadata(&token_file(&v.high)).unwrap().mode;
    // Only Unix has modes; elsewhere the file carries none to check.
    if v.high.platform.permission_model() == PermissionModel::Unix {
        assert_eq!(mode, Some(0o600));
    }
    v.sl.stop_screen(v.sl.screen_sessions()[0].id).unwrap();
    wait_ended(&v.high);
    wait_ended(&v.low);
    // As if an earlier selection was remembered: the fake capture keeps
    // the token it was started with.
    std::fs::write(token_file(&v.high), "kept-token").unwrap();

    v.sl.view_screen(&v.high.id).unwrap();

    wait_until("second live", || {
        let lives = screen_events(&v.high)
            .into_iter()
            .filter(is_live(Role::Sharer));
        lives.count() == 2
    });
    assert_eq!(token(&v.high).as_deref(), Some("kept-token"));
    assert!(
        screen_events(&v.high)
            .iter()
            .any(|e| matches!(e, ScreenEvent::Live { .. }))
    );
    wait_screen(&v.low, "viewing again", is_live(Role::Viewer));
}

#[test]
fn token_cleared_when_no_device_always_allows() {
    let v = saved();

    v.sh.set_feature(&v.low.id, Feature::Screen, FeatureState::Ask)
        .unwrap();

    assert_eq!(token(&v.high), None);
}

#[test]
fn token_cleared_on_forgetting_the_last_always_device() {
    let v = saved();

    v.high.forget(&v.low.id);

    assert_eq!(token(&v.high), None);
}

#[test]
fn failed_session_report_has_no_frame_or_token() {
    let v = saved();
    v.decode_while(|| !v.sink.frames().is_empty());
    v.sl.stop_screen(v.sl.screen_sessions()[0].id).unwrap();
    wait_ended(&v.high);
    wait_ended(&v.low);
    v.high.platform.inner.deny_capture(true);

    // High shows its screen on low; low says yes, the OS says no.
    let shared = asked(&v.low, &v.sl, 1, Answer::Accept, || {
        v.sh.share_screen(&v.low.id)
    });

    let error = shared.unwrap_err();
    let context = ReportContext::new("0.0.0", "linux", Some(&v.high.home));
    let report = ErrorReport::from_error(&error, &context);
    assert!(!report.message_chain.is_empty());
    let written = format!("{} {error:?}", serde_json::to_string(&report).unwrap());
    let token = token(&v.high).unwrap();
    assert!(!written.contains(&token), "{written}");
    // A fake frame is its number as 8 big-endian bytes.
    for frame in ["[0, 0, 0, 0, 0, 0, 0, 1]", "[0,0,0,0,0,0,0,1]"] {
        assert!(!written.contains(frame), "{written}");
    }
}
