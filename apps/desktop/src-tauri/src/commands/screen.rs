//! Screen sharing commands.

use carrova_core::ecosystem::{Role, ScreenSessionId, ScreenSettings};
use carrova_crypto::identity::DeviceId;
use carrova_link::StopReason;
use carrova_view::screen::{EndedView, ScreenSessionsView};
use tauri::{AppHandle, State};

use super::reply;
use crate::command_error::CommandError;
use crate::ops;
use crate::state::AppState;

/// `CarrovaPort.screenView`.
#[tauri::command]
pub async fn screen_view(
    app: AppHandle,
    state: State<'_, AppState>,
    device: DeviceId,
) -> Result<ScreenSessionId, CommandError> {
    reply(&app, ops::screen::screen_view(&state, device).await)
}

/// `CarrovaPort.screenShare`.
#[tauri::command]
pub async fn screen_share(
    app: AppHandle,
    state: State<'_, AppState>,
    device: DeviceId,
) -> Result<ScreenSessionId, CommandError> {
    reply(&app, ops::screen::screen_share(&state, device).await)
}

/// `CarrovaPort.screenStop`.
#[tauri::command]
pub async fn screen_stop(
    state: State<'_, AppState>,
    id: ScreenSessionId,
) -> Result<(), CommandError> {
    ops::screen::screen_stop(&state, id).await
}

/// `CarrovaPort.screenSessions`.
#[tauri::command]
pub async fn screen_sessions(
    state: State<'_, AppState>,
    now_ms: u64,
) -> Result<ScreenSessionsView, CommandError> {
    ops::screen::screen_sessions(&state, now_ms).await
}

/// `CarrovaPort.screenEnded`.
#[tauri::command]
pub async fn screen_ended(
    state: State<'_, AppState>,
    device: DeviceId,
    role: Role,
    seconds: u32,
    reason: StopReason,
) -> Result<EndedView, CommandError> {
    ops::screen::screen_ended(&state, device, role, seconds, reason).await
}

/// `CarrovaPort.screenSettings`.
#[tauri::command]
pub async fn screen_settings(state: State<'_, AppState>) -> Result<ScreenSettings, CommandError> {
    ops::screen::screen_settings(&state).await
}

/// `CarrovaPort.setScreenSettings`.
#[tauri::command]
pub async fn set_screen_settings(
    state: State<'_, AppState>,
    settings: ScreenSettings,
) -> Result<(), CommandError> {
    ops::screen::set_screen_settings(&state, settings).await
}
