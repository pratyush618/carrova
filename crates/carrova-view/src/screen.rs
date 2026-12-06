//! Presentation models of screen sessions: the share bar, the viewers, the
//! device page's screen actions, the note shown when a share starts and the
//! summary when one ends. Pure (no I/O, no escaping): front-ends escape
//! every peer-provided name themselves.

use carrova_core::ecosystem::{LinkedPeer, Role, ScreenSessionId, ScreenSessionView};
use carrova_crypto::identity::{DeviceId, Fingerprint};
use carrova_link::{FeatureState, StopReason};
use carrova_platform::OsKind;
use serde::Serialize;

/// The live screen sessions as the UI shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScreenSessionsView {
    /// This screen is being seen: the share bar (the indicator) shows.
    pub sharing: Option<ShareBarView>,
    /// The other devices' screens shown here.
    pub viewing: Vec<ViewerView>,
}

/// The share bar: who sees this screen, and for how long.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ShareBarView {
    /// The session, for Stop.
    pub id: ScreenSessionId,
    /// The viewing device's name.
    pub peer_name: String,
    /// Time live, `mm:ss` (`h:mm:ss` past an hour).
    pub elapsed: String,
    /// Frames are held (the screen is locked).
    pub paused: bool,
    /// The note shown as the share starts ([`share_note`]).
    pub note: ShareNote,
}

/// Another device's screen shown here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ViewerView {
    /// The session, for Stop and its frames.
    pub id: ScreenSessionId,
    /// The sharing device's name.
    pub peer_name: String,
    /// The sharer holds its frames (its screen is locked).
    pub paused: bool,
}

/// The name `device` has here; its fingerprint if it is not linked.
#[must_use]
pub fn device_name(peers: &[LinkedPeer], device: &DeviceId) -> String {
    peers
        .iter()
        .find(|p| p.id == *device)
        .map_or_else(|| Fingerprint::of(device).to_string(), |p| p.name.clone())
}

/// `sessions` of this device (running `os`) at `now_ms` (Unix
/// milliseconds), named from `peers`.
#[must_use]
pub fn screen_sessions_view(
    sessions: &[ScreenSessionView],
    peers: &[LinkedPeer],
    os: OsKind,
    now_ms: u64,
) -> ScreenSessionsView {
    let mut view = ScreenSessionsView {
        sharing: None,
        viewing: Vec::new(),
    };
    for s in sessions {
        let peer_name = device_name(peers, &s.device);
        match s.role {
            Role::Sharer => {
                view.sharing = Some(ShareBarView {
                    id: s.id,
                    peer_name,
                    elapsed: clock(now_ms.saturating_sub(s.since_ms) / 1000),
                    paused: s.paused,
                    note: share_note(os),
                });
            }
            Role::Viewer => view.viewing.push(ViewerView {
                id: s.id,
                peer_name,
                paused: s.paused,
            }),
        }
    }
    view
}

/// `secs` as `mm:ss`, or `h:mm:ss` from an hour on.
fn clock(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// What the device page offers for another device's screen ("View screen",
/// "Share screen"): both need the other device's `screen` setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScreenAction {
    /// It can be asked.
    View,
    /// Shown greyed out, with why.
    Greyed {
        /// Why it cannot be asked.
        reason: GreyReason,
    },
}

/// Why a screen action is greyed out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum GreyReason {
    /// The other device says Never ("Never on Pixel 8").
    Never,
    /// It runs an older Carrova (`Update Carrova on <device> to share screens`).
    NeedsUpdate,
    /// Its OS cannot share its screen yet ("This computer can't share its
    /// screen yet").
    CantShare,
}

/// The screen action for a device whose `screen` setting is `remote`
/// (the target decides, not this side), which `peer_supports` screen
/// sessions (`false` once it refused one as unknown) and runs `os`.
#[must_use]
pub fn device_screen_action(remote: FeatureState, peer_supports: bool, os: OsKind) -> ScreenAction {
    let reason = if !peer_supports {
        // An older Carrova reads `screen` as off too: updating is the fix.
        GreyReason::NeedsUpdate
    } else if matches!(os, OsKind::Windows | OsKind::MacOs) {
        GreyReason::CantShare
    } else if remote == FeatureState::Off {
        GreyReason::Never
    } else {
        return ScreenAction::View;
    };
    ScreenAction::Greyed { reason }
}

/// The one-line note shown when a share starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ShareNote {
    /// `Apps that protect their content show black to <Peer>.`
    Protected,
    /// `Everything on this screen is visible to <Peer>.`
    EverythingVisible,
}

/// The share note of a device running `os`: Linux has no protected
/// content, so everything shows.
#[must_use]
pub fn share_note(os: OsKind) -> ShareNote {
    match os {
        OsKind::Linux => ShareNote::EverythingVisible,
        OsKind::Windows | OsKind::MacOs | OsKind::Android => ShareNote::Protected,
    }
}

/// What the end note says first (a text key).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum EndedTitle {
    /// This screen was seen: `<Peer> stopped viewing this screen`.
    StoppedViewing,
    /// The other screen was shown here: `<Peer> stopped showing its screen`.
    StoppedShowing,
}

/// Why it ended (a text key).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum EndedWhy {
    /// Someone stopped it, or the app quit.
    Stopped,
    /// A setting changed (Never, "No one", the device forgotten).
    Policy,
    /// The shared screen locked.
    Locked,
    /// The OS refused or ended the capture.
    System,
    /// Something went wrong.
    Failed,
}

/// The note when a session ends: who, what, why and how long.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct EndedView {
    /// The other device's name.
    pub peer_name: String,
    /// What ended.
    pub title_key: EndedTitle,
    /// Why.
    pub why_key: EndedWhy,
    /// Minutes live, every started minute counted ("Watched for 12 min").
    pub minutes: u32,
}

/// The end note of a session with `peer_name` where this device was
/// `role`, live for `seconds`, ended for `reason`.
#[must_use]
pub fn ended_view(peer_name: &str, role: Role, seconds: u32, reason: StopReason) -> EndedView {
    let why_key = match reason {
        StopReason::User | StopReason::Quit => EndedWhy::Stopped,
        StopReason::Policy => EndedWhy::Policy,
        StopReason::Locked => EndedWhy::Locked,
        StopReason::OsDenied | StopReason::OsEnded => EndedWhy::System,
        StopReason::Protocol | StopReason::Unsupported | StopReason::Unknown => EndedWhy::Failed,
    };
    EndedView {
        peer_name: peer_name.to_owned(),
        title_key: match role {
            Role::Sharer => EndedTitle::StoppedViewing,
            Role::Viewer => EndedTitle::StoppedShowing,
        },
        why_key,
        minutes: seconds.div_ceil(60),
    }
}
