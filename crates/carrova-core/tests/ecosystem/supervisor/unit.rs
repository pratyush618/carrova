//! Which features a request may use toward a device: screen and input
//! follow only the target's policy.

#![allow(clippy::unwrap_used, clippy::panic)]

use carrova_link::{Feature, FeatureState, PolicyDoc};

use super::check_feature;
use crate::error::CoreError;

fn doc(screen: FeatureState) -> PolicyDoc {
    let mut doc = PolicyDoc::computer_defaults();
    doc.features.insert(Feature::Screen, screen);
    doc
}

#[test]
fn initiator_never_does_not_block_request() {
    let (local, remote) = (doc(FeatureState::Off), doc(FeatureState::Ask));
    assert!(check_feature(&local, Some(&remote), Feature::Screen).is_ok());
}

#[test]
fn remote_off_blocks_request() {
    let local = doc(FeatureState::On);
    for remote in [Some(doc(FeatureState::Off)), None] {
        let checked = check_feature(&local, remote.as_ref(), Feature::Screen);
        assert!(
            matches!(checked, Err(CoreError::FeatureOff(Feature::Screen))),
            "{checked:?}"
        );
    }
}

#[test]
fn two_sided_features_still_need_both() {
    let mut local = PolicyDoc::computer_defaults();
    local.features.insert(Feature::Ring, FeatureState::On);
    let remote = PolicyDoc::computer_defaults();
    let checked = check_feature(&local, Some(&remote), Feature::Ring);
    assert!(matches!(checked, Err(CoreError::FeatureOff(Feature::Ring))));
}
