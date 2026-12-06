//! Screen sessions: ask to see a linked device's screen or show this one,
//! stop them, and the share bar's, device page's and end note's views.
//! Sessions run only in the supervisor this app hosts (it shows the
//! indicator); their events reach the UI as [`ScreenEvent`]s of the
//! link session.
//!
//! [`ScreenEvent`]: carrova_core::ecosystem::ScreenEvent

use carrova_core::CoreError;
use carrova_core::ecosystem::{
    FrameOutcome, Role, ScreenSessionId, ScreenSettings, Supervisor, SupervisorHandle,
};
use carrova_crypto::identity::DeviceId;
use carrova_link::StopReason;
use carrova_platform::Codec;
use carrova_view::screen::{
    EndedView, ScreenSessionsView, device_name, ended_view, screen_sessions_view,
};

use crate::command_error::CommandError;
use crate::ops::ecosystem::with_link;
use crate::state::AppState;

/// The supervisor running in this process: screen sessions need the app
/// that shows their indicator, so one served elsewhere (`carrova link
/// serve`) runs none.
fn hosted(link: &SupervisorHandle) -> Result<&Supervisor, CoreError> {
    match link {
        SupervisorHandle::Local(server) => Ok(server.supervisor()),
        SupervisorHandle::Remote(_) => Err(CoreError::ScreenUnavailable),
    }
}

/// Ask to see `device`'s screen here; resolves once it is accepted (the
/// session then runs).
///
/// # Errors
///
/// As [`Supervisor::view_screen`].
pub async fn screen_view(
    state: &AppState,
    device: DeviceId,
) -> Result<ScreenSessionId, CommandError> {
    with_link(state, move |link| hosted(link)?.view_screen(&device)).await
}

/// Ask to show this screen on `device`; as [`screen_view`].
///
/// # Errors
///
/// As [`Supervisor::share_screen`].
pub async fn screen_share(
    state: &AppState,
    device: DeviceId,
) -> Result<ScreenSessionId, CommandError> {
    with_link(state, move |link| hosted(link)?.share_screen(&device)).await
}

/// End session `id`, or withdraw its request.
///
/// # Errors
///
/// It already ended, or the supervisor cannot be reached.
pub async fn screen_stop(state: &AppState, id: ScreenSessionId) -> Result<(), CommandError> {
    with_link(state, move |link| link.stop_screen(id)).await
}

/// End every screen session and withdraw every request (the tray's Stop
/// sharing).
///
/// # Errors
///
/// The supervisor is not ready or cannot be reached.
pub async fn stop_all_screens(state: &AppState) -> Result<(), CommandError> {
    with_link(state, SupervisorHandle::stop_all_screens).await
}

/// The live sessions at `now_ms` (Unix milliseconds): the share bar and
/// the screens shown here.
///
/// # Errors
///
/// The supervisor is not ready or cannot be reached.
pub async fn screen_sessions(
    state: &AppState,
    now_ms: u64,
) -> Result<ScreenSessionsView, CommandError> {
    let os = state.platform.os();
    with_link(state, move |link| {
        let sessions = link.screen_sessions()?;
        let peers = link.status()?;
        Ok(screen_sessions_view(&sessions, &peers, os, now_ms))
    })
    .await
}

/// The end note of a session (`ScreenEvent::Ended`'s fields).
///
/// # Errors
///
/// The supervisor is not ready or cannot be reached.
pub async fn screen_ended(
    state: &AppState,
    device: DeviceId,
    role: Role,
    seconds: u32,
    reason: StopReason,
) -> Result<EndedView, CommandError> {
    with_link(state, move |link| {
        let name = device_name(&link.status()?, &device);
        Ok(ended_view(&name, role, seconds, reason))
    })
    .await
}

/// The viewer is done with frame `seq` of session `id`.
///
/// # Errors
///
/// The session ended, or the supervisor cannot be reached.
pub async fn screen_frame_done(
    state: &AppState,
    id: ScreenSessionId,
    seq: u64,
    outcome: FrameOutcome,
) -> Result<(), CommandError> {
    with_link(state, move |link| link.frame_done(id, seq, outcome)).await
}

/// The codecs the UI decodes, most preferred first.
///
/// # Errors
///
/// The supervisor is not ready or cannot be reached.
pub async fn screen_set_decoders(state: &AppState, codecs: Vec<Codec>) -> Result<(), CommandError> {
    with_link(state, move |link| link.set_decodable_codecs(codecs.clone())).await
}

/// The user's screen settings.
///
/// # Errors
///
/// The supervisor is not ready or cannot be reached.
pub async fn screen_settings(state: &AppState) -> Result<ScreenSettings, CommandError> {
    with_link(state, SupervisorHandle::screen_settings).await
}

/// Save and apply the user's screen settings.
///
/// # Errors
///
/// As [`screen_settings`], or they could not be saved.
pub async fn set_screen_settings(
    state: &AppState,
    settings: ScreenSettings,
) -> Result<(), CommandError> {
    with_link(state, move |link| link.set_screen_settings(settings)).await
}
