//! Public-API tests for the feature policy and two-sided gate.

#[path = "../support/mod.rs"]
mod support;

use FeatureState::{Ask, Off, On};
use carrova_link::{
    Feature, FeatureState, Group, LinkError, PolicyDoc, allowed, effective, new_computer_defaults,
};

fn doc(f: Feature, s: FeatureState) -> PolicyDoc {
    PolicyDoc {
        version: 1,
        features: [(f, s)].into(),
    }
}

#[test]
fn gate_requires_both_sides() {
    for f in Feature::PHASE2 {
        let states = match f.group() {
            Group::Quiet => [On, Off],
            Group::Ask => [Ask, Off],
            Group::View => unreachable!("phase 2 has no view feature"),
        };
        for local in states {
            for remote in states {
                let want = if local == Off || remote == Off {
                    Off
                } else {
                    local
                };
                assert_eq!(
                    allowed(&doc(f, local), &doc(f, remote), f),
                    want,
                    "{f:?} {local:?} {remote:?}"
                );
            }
        }
    }
}

#[test]
fn phase2_features_are_quiet() {
    for f in [Feature::Notifications, Feature::Messages, Feature::Calls] {
        assert_eq!(f.group(), Group::Quiet, "{f:?}");
        assert!(Feature::PHASE2.contains(&f), "{f:?}");
        assert_eq!(allowed(&doc(f, On), &doc(f, On), f), On);
        assert!(matches!(
            doc(f, Ask).validated(),
            Err(LinkError::InvalidState { .. })
        ));
    }
}

#[test]
fn screen_is_view_group_input_is_ask() {
    assert_eq!(Feature::Screen.group(), Group::View);
    assert_eq!(Feature::Input.group(), Group::Ask);
    assert!(Feature::PHASE3.starts_with(&Feature::PHASE2));
    assert_eq!(
        &Feature::PHASE3[Feature::PHASE2.len()..],
        &[Feature::Screen, Feature::Input]
    );
}

#[test]
fn view_group_accepts_on_ask_off() {
    for state in [On, Ask, Off] {
        let screen = doc(Feature::Screen, state);
        assert!(screen.clone().validated().is_ok(), "{state:?}");
        assert_eq!(screen.get(Feature::Screen), state);
    }
    assert!(matches!(
        doc(Feature::Input, On).validated(),
        Err(LinkError::InvalidState { .. })
    ));
    assert_eq!(doc(Feature::Input, On).get(Feature::Input), Off);
}

#[test]
fn new_computer_defaults_take_screen_setting() {
    for screen in [On, Ask, Off] {
        let got = new_computer_defaults(screen);
        assert_eq!(got.get(Feature::Screen), screen);
        assert_eq!(got.get(Feature::Input), Off);
        assert!(Feature::PHASE2.iter().all(|&f| got.get(f) == Off));
        assert_eq!(got.features.len(), Feature::PHASE3.len());
        assert!(got.validated().is_ok());
    }
}

#[test]
fn existing_doc_without_screen_reads_off() {
    let old = PolicyDoc::computer_defaults();
    assert!(!old.features.contains_key(&Feature::Screen));
    assert_eq!(old.get(Feature::Screen), Off);
    assert_eq!(old.get(Feature::Input), Off);
}

#[test]
fn effective_screen_is_targets_value() {
    let f = Feature::Screen;
    assert_eq!(effective(&doc(f, Off), &doc(f, Ask), f), Ask);
    assert_eq!(effective(&doc(f, On), &doc(f, Off), f), Off);
    assert_eq!(effective(&doc(f, Off), &doc(f, On), f), On);
    let f = Feature::Input;
    assert_eq!(effective(&doc(f, Off), &doc(f, Ask), f), Ask);
}

#[test]
fn effective_other_features_two_sided() {
    for f in Feature::PHASE2 {
        let on = if f.group() == Group::Ask { Ask } else { On };
        for (local, remote) in [(on, on), (on, Off), (Off, on), (Off, Off)] {
            assert_eq!(
                effective(&doc(f, local), &doc(f, remote), f),
                allowed(&doc(f, local), &doc(f, remote), f),
                "{f:?} {local:?} {remote:?}"
            );
        }
    }
}

#[test]
fn quiet_feature_rejects_ask() {
    assert!(matches!(
        doc(Feature::Clipboard, Ask).validated(),
        Err(LinkError::InvalidState { .. })
    ));
    assert!(matches!(
        doc(Feature::Files, On).validated(),
        Err(LinkError::InvalidState { .. })
    ));
    assert!(doc(Feature::Clipboard, On).validated().is_ok());
    assert!(doc(Feature::Files, Ask).validated().is_ok());
}

#[test]
fn defaults_match_spec() {
    let phone = PolicyDoc::phone_defaults();
    assert_eq!(
        [
            Feature::Clipboard,
            Feature::Files,
            Feature::Handoff,
            Feature::Ring,
            Feature::Notifications,
            Feature::Messages,
            Feature::Calls,
            Feature::Screen,
            Feature::Input
        ]
        .map(|f| phone.get(f)),
        [On, Ask, Ask, On, On, Off, Off, Ask, Off]
    );
    let computer = PolicyDoc::computer_defaults();
    assert!(Feature::PHASE2.iter().all(|&f| computer.get(f) == Off));
    assert!(phone.validated().is_ok() && computer.validated().is_ok());
}

#[test]
fn phone_defaults_match_spec() {
    let got = serde_json::to_value(PolicyDoc::phone_defaults()).unwrap();
    let want: serde_json::Value = serde_json::from_str(
        r#"{"version":1,"features":{"clipboard":"on","files":"ask","handoff":"ask","ring":"on","notifications":"on","messages":"off","calls":"off","screen":"ask","input":"off"}}"#,
    )
    .unwrap();
    assert_eq!(got, want);
}

#[test]
fn forward_compatible_remote_doc() {
    let json = r#"{"version":2,"features":{"clipboard":"on","input":"on","wallet":"on","ring":"prompt","files":"ask"}}"#;
    let doc: PolicyDoc = serde_json::from_str(json).unwrap();
    assert_eq!(doc.get(Feature::Clipboard), On);
    assert_eq!(doc.get(Feature::Files), Ask);
    assert_eq!(doc.get(Feature::Ring), Off, "unknown state reads off");
    assert_eq!(doc.get(Feature::Input), Off, "state outside its group");
}

#[test]
fn invalid_group_state_reads_off() {
    let files_on = doc(Feature::Files, On);
    assert_eq!(files_on.get(Feature::Files), Off);
    assert_eq!(allowed(&files_on, &files_on, Feature::Files), Off);
    assert_eq!(doc(Feature::Ring, Ask).get(Feature::Ring), Off);
}

#[test]
fn policy_lane_roundtrip_drops_unknown_features() {
    use carrova_link::{LaneKind, PolicyUpdate, accept_lane, open_lane, recv_policy, send_policy};
    use serde::Serialize;

    #[derive(Serialize)]
    struct Newer {
        version: u32,
        features: std::collections::BTreeMap<&'static str, &'static str>,
    }

    let (a, b) = support::linked();
    std::thread::scope(|s| {
        let peer = s.spawn(|| {
            let (kind, _, mut stream) = accept_lane(&b, &support::Open, support::T).unwrap();
            assert_eq!(kind, LaneKind::Policy);
            let first = recv_policy(&mut stream, support::T).unwrap();
            // A newer peer's document: unknown feature and state are tolerated.
            stream
                .send(&Newer {
                    version: 2,
                    features: [("clipboard", "on"), ("teleport", "ask")].into(),
                })
                .unwrap();
            first
        });
        let mut stream = open_lane(&a, LaneKind::Policy).unwrap();
        let mine = PolicyUpdate {
            doc: PolicyDoc::phone_defaults(),
            name: Some("Pixel 8".into()),
        };
        send_policy(&mut stream, &mine).unwrap();
        let theirs = recv_policy(&mut stream, support::T).unwrap();
        assert_eq!(peer.join().unwrap(), mine);
        assert_eq!(theirs.name, None);
        assert_eq!(theirs.doc.get(Feature::Clipboard), On);
        assert_eq!(theirs.doc.features.len(), 1);
    });
}

#[test]
fn policy_update_name_is_compatible_with_older_peers() {
    use carrova_link::PolicyUpdate;

    fn cbor(v: &impl serde::Serialize) -> Vec<u8> {
        let mut out = Vec::new();
        ciborium::into_writer(v, &mut out).unwrap();
        out
    }
    // An older peer's update is its bare document: no name.
    let old: PolicyUpdate =
        ciborium::from_reader(cbor(&PolicyDoc::phone_defaults()).as_slice()).unwrap();
    assert_eq!(old.doc, PolicyDoc::phone_defaults());
    assert_eq!(old.name, None);
    // An older peer reads a named update as the document alone.
    let named = PolicyUpdate {
        doc: PolicyDoc::phone_defaults(),
        name: Some("Pixel 8".into()),
    };
    let read: PolicyDoc = ciborium::from_reader(cbor(&named).as_slice()).unwrap();
    assert_eq!(read, PolicyDoc::phone_defaults());
}
