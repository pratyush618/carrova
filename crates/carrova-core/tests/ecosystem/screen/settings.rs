//! The user's screen settings: defaults, saved across restarts in
//! `<state>/screen/settings.json` (`600`).

use std::path::PathBuf;

use carrova_core::ecosystem::{ScreenSettings, WhoCanAsk};
use carrova_link::{FeatureState, PolicyDoc};
use carrova_platform::{PermissionModel, Platform};

use crate::supervisor::device::{Device, fast, pair};

fn settings_file(device: &Device) -> PathBuf {
    device
        .platform
        .state_dir()
        .unwrap()
        .join("screen/settings.json")
}

#[test]
fn settings_default_and_roundtrip() {
    let (low, _high, _) = pair(&PolicyDoc::phone_defaults());
    let sl = low.start(fast());
    assert_eq!(
        sl.screen_settings(),
        ScreenSettings {
            who_can_ask: WhoCanAsk::Linked,
            new_links: FeatureState::Ask,
        }
    );
    assert_eq!(sl.screen_settings(), ScreenSettings::default());

    let changed = ScreenSettings {
        who_can_ask: WhoCanAsk::NoOne,
        new_links: FeatureState::On,
    };
    sl.set_screen_settings(changed).unwrap();
    sl.stop();

    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(settings_file(&low)).unwrap()).unwrap();
    assert_eq!(
        saved,
        serde_json::json!({ "version": 1, "who_can_ask": "no_one", "new_links": "on" })
    );
    assert_eq!(low.start(fast()).screen_settings(), changed);
}

#[test]
fn settings_file_is_0600() {
    let (low, _high, _) = pair(&PolicyDoc::phone_defaults());
    let sl = low.start(fast());
    sl.set_screen_settings(ScreenSettings::default()).unwrap();
    let mode = low.platform.metadata(&settings_file(&low)).unwrap().mode;
    // Only Unix has modes; elsewhere the file carries none to check.
    if low.platform.permission_model() == PermissionModel::Unix {
        assert_eq!(mode, Some(0o600));
    }
}
