//! Feature policy documents and the two-sided gate.

use std::collections::BTreeMap;
use std::time::Duration;

use carrova_transport::Stream;
use serde::{Deserialize, Deserializer, Serialize};

use crate::LinkError;

/// A feature a link can carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Feature {
    /// Clipboard sync.
    Clipboard,
    /// File offers.
    Files,
    /// URL / file handoff.
    Handoff,
    /// Ring a device.
    Ring,
    /// Phone notifications mirrored to a computer.
    Notifications,
    /// SMS read and sent from a computer.
    Messages,
    /// Phone calls rung and answered on a computer.
    Calls,
    /// Seeing another device's screen (asked or allowed on the device seen).
    Screen,
    /// Controlling another device's input (asked on the device controlled).
    Input,
}

/// Which states a feature accepts: silent (`on`), per-offer approval (`ask`), or either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Group {
    /// States `on` / `off`.
    Quiet,
    /// States `ask` / `off`.
    Ask,
    /// States `on` / `ask` / `off`.
    View,
}

/// One feature's setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum FeatureState {
    /// Runs without asking.
    On,
    /// Runs after a per-offer approval.
    Ask,
    /// Disabled; also what any state this version does not know reads as.
    #[serde(other)]
    Off,
}

impl Feature {
    /// Features active in Phase 2.
    pub const PHASE2: [Self; 7] = [
        Self::Clipboard,
        Self::Files,
        Self::Handoff,
        Self::Ring,
        Self::Notifications,
        Self::Messages,
        Self::Calls,
    ];

    /// Features active in Phase 3: Phase 2's, then `Screen` and `Input`.
    pub const PHASE3: [Self; 9] = [
        Self::Clipboard,
        Self::Files,
        Self::Handoff,
        Self::Ring,
        Self::Notifications,
        Self::Messages,
        Self::Calls,
        Self::Screen,
        Self::Input,
    ];

    /// The group that decides which states this feature accepts.
    #[must_use]
    pub fn group(self) -> Group {
        match self {
            Self::Clipboard | Self::Ring | Self::Notifications | Self::Messages | Self::Calls => {
                Group::Quiet
            }
            Self::Files | Self::Handoff | Self::Input => Group::Ask,
            Self::Screen => Group::View,
        }
    }
}

/// A device's per-feature policy as stored and sent on the policy lane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyDoc {
    /// Schema version (1).
    pub version: u32,
    /// Explicit settings; anything missing reads `Off`. Unknown keys are dropped on decode.
    #[serde(deserialize_with = "known_features")]
    pub features: BTreeMap<Feature, FeatureState>,
}

impl PolicyDoc {
    fn with(features: impl IntoIterator<Item = (Feature, FeatureState)>) -> Self {
        Self {
            version: 1,
            features: features.into_iter().collect(),
        }
    }

    /// Setting for `f`; missing features and states outside its group read `Off`.
    #[must_use]
    pub fn get(&self, f: Feature) -> FeatureState {
        let state = self.features.get(&f).copied().unwrap_or(FeatureState::Off);
        if state_fits(f.group(), state) {
            state
        } else {
            FeatureState::Off
        }
    }

    /// Strict check for local writes: rejects states outside the feature's group
    /// (quiet: on/off, ask: ask/off, view: on/ask/off).
    pub fn validated(self) -> Result<Self, LinkError> {
        for (&feature, &state) in &self.features {
            if !state_fits(feature.group(), state) {
                return Err(LinkError::InvalidState { feature, state });
            }
        }
        Ok(self)
    }

    /// Defaults for a newly linked phone.
    #[must_use]
    pub fn phone_defaults() -> Self {
        use FeatureState::{Ask, Off, On};
        Self::with([
            (Feature::Clipboard, On),
            (Feature::Files, Ask),
            (Feature::Handoff, Ask),
            (Feature::Ring, On),
            (Feature::Notifications, On),
            (Feature::Messages, Off),
            (Feature::Calls, Off),
            (Feature::Screen, Ask),
            (Feature::Input, Off),
        ])
    }

    /// Defaults for an existing known computer: every Phase 2 feature off
    /// (and, being missing, `Screen` and `Input` too).
    #[must_use]
    pub fn computer_defaults() -> Self {
        Self::with(Feature::PHASE2.map(|f| (f, FeatureState::Off)))
    }
}

/// Defaults for a newly linked computer: [`PolicyDoc::computer_defaults`]
/// with `screen` from the user's "Newly linked devices" setting and `Input` off.
#[must_use]
pub fn new_computer_defaults(screen: FeatureState) -> PolicyDoc {
    let mut doc = PolicyDoc::computer_defaults();
    doc.features.insert(Feature::Screen, screen);
    doc.features.insert(Feature::Input, FeatureState::Off);
    doc
}

/// Policy lane message: the sender's whole document, decoded tolerantly
/// by [`PolicyDoc`] itself, and its current device name beside the
/// document's fields (older peers send and ignore none).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyUpdate {
    /// The sender's policy.
    #[serde(flatten)]
    pub doc: PolicyDoc,
    /// The sender's device name: untrusted, to be cleaned before display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Send `update` on a policy lane.
pub fn send_policy(stream: &mut Stream, update: &PolicyUpdate) -> Result<(), LinkError> {
    Ok(stream.send(update)?)
}

/// Receive the peer's policy update, waiting at most `t`.
pub fn recv_policy(stream: &mut Stream, t: Duration) -> Result<PolicyUpdate, LinkError> {
    Ok(stream.recv(t)?)
}

/// Effective state of `f` on a link: `Off` if either side is off, else the
/// stricter side (`Ask` beats `On`).
#[must_use]
pub fn allowed(local: &PolicyDoc, remote: &PolicyDoc, f: Feature) -> FeatureState {
    match (local.get(f), remote.get(f)) {
        (FeatureState::Off, _) | (_, FeatureState::Off) => FeatureState::Off,
        (FeatureState::Ask, _) | (_, FeatureState::Ask) => FeatureState::Ask,
        _ => FeatureState::On,
    }
}

/// Effective state of `f` on a link where `remote` is the other device.
/// `Screen` and `Input` are directional: only the device being seen or
/// controlled (the remote) decides, so its setting is the answer. Every
/// other feature is two-sided ([`allowed`]).
#[must_use]
pub fn effective(local: &PolicyDoc, remote: &PolicyDoc, f: Feature) -> FeatureState {
    match f {
        Feature::Screen | Feature::Input => remote.get(f),
        _ => allowed(local, remote, f),
    }
}

/// Whether `state` is valid for a feature of `group`.
fn state_fits(group: Group, state: FeatureState) -> bool {
    matches!(
        (group, state),
        (_, FeatureState::Off)
            | (Group::Quiet | Group::View, FeatureState::On)
            | (Group::Ask | Group::View, FeatureState::Ask)
    )
}

/// Decodes the feature map, dropping keys this version does not know.
fn known_features<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<Feature, FeatureState>, D::Error> {
    #[derive(Deserialize, PartialEq, Eq, PartialOrd, Ord)]
    #[serde(untagged)]
    enum Key {
        Known(Feature),
        Unknown(String),
    }
    let raw = BTreeMap::<Key, FeatureState>::deserialize(d)?;
    Ok(raw
        .into_iter()
        .filter_map(|(k, v)| match k {
            Key::Known(f) => Some((f, v)),
            Key::Unknown(_) => None,
        })
        .collect())
}
