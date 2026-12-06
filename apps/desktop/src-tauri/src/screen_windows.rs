//! The screen sessions' own windows: a `viewer-<id>` window for each
//! screen shown here, and the `sharebar`, a small always-on-top window
//! while this screen is seen. Opened from the link's `screen_session`
//! events; the UI renders each (`windowOf` in `engine/hosts.ts`). Which
//! window an event opens or closes is [`window_change`]; this only applies
//! it, and keeps who sees this screen for the tray ([`Sharing`]). Never
//! logs session ids.

use std::sync::{Mutex, PoisonError};

use carrova_core::ecosystem::{Role, ScreenEvent, ScreenSessionId, SupervisorHandle};
use carrova_crypto::identity::DeviceId;
use carrova_view::ipc::EVENT_CHANNEL;
use carrova_view::screen::device_name;
use tauri::{AppHandle, Listener, Manager, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};

use crate::ops::screen;
use crate::state::AppState;
use crate::tray;

#[cfg(test)]
#[path = "../tests/screen_windows/unit.rs"]
mod tests;

/// The share bar's window label.
pub const SHAREBAR_WINDOW: &str = "sharebar";

/// Label prefix of a viewer window, before its session's id.
const VIEWER_PREFIX: &str = "viewer-";

/// The share bar's size (logical px): the bar fills its window.
const SHAREBAR_SIZE: (f64, f64) = (560.0, 56.0);

/// What a screen event does to the windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowChange {
    /// Show session `id`'s picture in its own window.
    OpenViewer(ScreenSessionId),
    /// This screen is seen by `device`: show the share bar.
    OpenShareBar(DeviceId),
    /// This screen is no longer seen: close the share bar.
    CloseShareBar,
}

/// The window `event` opens or closes, if any. A viewer window closes
/// itself once its session leaves the list, so its end changes nothing.
#[must_use]
pub fn window_change(event: &ScreenEvent) -> Option<WindowChange> {
    match *event {
        ScreenEvent::Live {
            id,
            role: Role::Viewer,
            ..
        } => Some(WindowChange::OpenViewer(id)),
        ScreenEvent::Live {
            device,
            role: Role::Sharer,
            ..
        } => Some(WindowChange::OpenShareBar(device)),
        ScreenEvent::Ended {
            role: Role::Sharer, ..
        } => Some(WindowChange::CloseShareBar),
        _ => None,
    }
}

/// Session `id`'s viewer window label.
#[must_use]
pub fn viewer_label(id: ScreenSessionId) -> String {
    // The id serialises as a plain number (as the UI reads it back).
    let number = serde_json::to_string(&id).unwrap_or_default();
    format!("{VIEWER_PREFIX}{number}")
}

/// The session a viewer window `label` shows, if it is one.
#[must_use]
pub fn viewer_session(label: &str) -> Option<ScreenSessionId> {
    let number = label.strip_prefix(VIEWER_PREFIX)?;
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    serde_json::from_str(number).ok()
}

/// The screen event a bridge event payload carries, if it is one.
pub(crate) fn screen_event(payload: &str) -> Option<ScreenEvent> {
    let mut event: serde_json::Value = serde_json::from_str(payload).ok()?;
    if event["kind"] != "engine" || event["event"]["event"] != "screen_session" {
        return None;
    }
    serde_json::from_value(event["event"].take()).ok()
}

/// The name of the device seeing this screen, while one does (the tray's
/// live item).
#[derive(Debug, Default)]
pub struct Sharing(Mutex<Option<String>>);

impl Sharing {
    /// The viewing device's name, while this screen is seen.
    pub fn peer(&self) -> Option<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, peer: Option<String>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = peer;
    }
}

/// Follow the link's screen events: open or close their windows, and
/// refresh the tray's live item.
pub fn start(app: &AppHandle) {
    app.manage(Sharing::default());
    let handle = app.clone();
    app.listen_any(EVENT_CHANNEL, move |event| {
        let Some(change) = screen_event(event.payload())
            .as_ref()
            .and_then(window_change)
        else {
            return;
        };
        let sharing = match change {
            WindowChange::OpenShareBar(device) => Some(Some(peer_name(&handle, &device))),
            WindowChange::CloseShareBar => Some(None),
            WindowChange::OpenViewer(_) => None,
        };
        if let (Some(peer), Some(state)) = (sharing, handle.try_state::<Sharing>()) {
            state.set(peer);
        }
        tray::on_main(&handle, move |app| {
            apply(app, change);
            tray::refresh_shown_tray(app);
        });
    });
}

/// `device`'s name here (off the main thread: it asks the supervisor).
fn peer_name(app: &AppHandle, device: &DeviceId) -> String {
    let peers = app
        .try_state::<AppState>()
        .and_then(|state| state.link.get()?.call(SupervisorHandle::status).ok())
        .unwrap_or_default();
    device_name(&peers, device)
}

/// The share bar stays while this screen is seen (the app closes it); a
/// closed viewer window ends its session.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } if window.label() == SHAREBAR_WINDOW => {
            api.prevent_close();
        }
        WindowEvent::Destroyed => {
            let Some(id) = viewer_session(window.label()) else {
                return;
            };
            let Some(state) = window.try_state::<AppState>() else {
                return;
            };
            let state = state.inner().clone();
            tauri::async_runtime::spawn(async move {
                // Already over when the window closed itself at its end.
                let _ = screen::screen_stop(&state, id).await;
            });
        }
        _ => {}
    }
}

fn apply(app: &AppHandle, change: WindowChange) {
    let built = match change {
        WindowChange::OpenViewer(id) => open_viewer(app, &viewer_label(id)),
        WindowChange::OpenShareBar(_) => open_sharebar(app),
        WindowChange::CloseShareBar => {
            // `destroy`, as `close` is refused while sharing (above).
            app.get_webview_window(SHAREBAR_WINDOW)
                .map_or(Ok(()), |w| w.destroy())
        }
    };
    if let Err(error) = built {
        tracing::warn!(%error, "could not open or close a screen window");
    }
}

/// A plain window for the picture, in front: the user asked to see it.
fn open_viewer(app: &AppHandle, label: &str) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(label) {
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("Carrova")
        .inner_size(1280.0, 800.0)
        .min_inner_size(480.0, 320.0)
        .center()
        .build()
        .map(drop)
}

/// The share bar at the top middle of the main screen, on every workspace,
/// above other windows; it never takes the keyboard.
fn open_sharebar(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(SHAREBAR_WINDOW) {
        return window.show();
    }
    let (width, height) = SHAREBAR_SIZE;
    let mut builder =
        WebviewWindowBuilder::new(app, SHAREBAR_WINDOW, WebviewUrl::App("index.html".into()))
            .title("Carrova")
            .inner_size(width, height)
            // Pinned both ways: GTK otherwise grows an undecorated window to its minimum (~200 px).
            .min_inner_size(width, height)
            .max_inner_size(width, height)
            .resizable(false)
            .decorations(false)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .skip_taskbar(true)
            .focused(false);
    if let Some(monitor) = app.primary_monitor()? {
        let scale = monitor.scale_factor();
        let at = monitor.position().to_logical::<f64>(scale);
        let size = monitor.size().to_logical::<f64>(scale);
        builder = builder.position(at.x + (size.width - width) / 2.0, at.y + 8.0);
    }
    builder.build().map(drop)
}
