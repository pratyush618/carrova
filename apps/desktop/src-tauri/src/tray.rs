//! The main window in background mode, and the tray icon that stands in
//! for it while it is closed. What to do comes from [`crate::ops::background`];
//! this only applies it to the window and the tray.
//!
//! Closing the window to the tray destroys it (its webview's memory goes
//! with it); opening recreates it under the same label from the app
//! config, and the UI loads its state afresh. While a move or an app
//! update install runs the window is only hidden (its screen cannot be
//! rebuilt), and closed for real once the bridge goes idle. The tray icon
//! exists only while the window is closed or hidden, and keeps the app
//! from exiting.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use carrova_core::time::now_unix;
use carrova_crypto::identity::DeviceId;
use carrova_link::Feature;
use carrova_platform::DirWatch;
use carrova_view::devices::VisibilityChoice;
use carrova_view::ecosystem::LinkedDeviceView;
use carrova_view::ipc::CallAction;
use carrova_view::ipc::EVENT_CHANNEL;
use carrova_view::notice::POPUP_TITLE;
use carrova_view::tray::{
    CloseAction, TrayCall, TrayItem, TrayLive, TrayModel, tray_menu, tray_tooltip, tray_visibility,
};
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Listener, Manager, RunEvent, WebviewWindow, WebviewWindowBuilder, Window,
    WindowEvent,
};
use tauri_plugin_dialog::DialogExt;

use crate::call_window::LastCall;
use crate::ops::{background, devices, ecosystem, phone, screen};
use crate::screen_windows::Sharing;
use crate::send_request;
use crate::state::AppState;
use crate::updater::UpdateControl;

/// Launch flag of start at sign-in: start in the background, no window.
pub const BACKGROUND_FLAG: &str = "--background";

/// The label of the app's one window (also the tray icon's id).
const MAIN_WINDOW: &str = "main";

/// Id prefix of a "Send clipboard to…" item, before the device's id.
const CLIP_ITEM: &str = "clip:";

/// Id prefix of a "Ring <device>" item, before the device's id.
const RING_ITEM: &str = "ring:";

/// Whether the tray icon shows, whether its menu says a move runs, and how
/// many devices it last found nearby. It is built once, then only hidden:
/// Tauri keeps a handle to it, so dropping ours would not remove it.
#[derive(Default)]
struct TrayShown {
    shown: AtomicBool,
    moving: AtomicBool,
    nearby: Mutex<Option<u32>>,
    /// The "everyone" deadline a menu rebuild is waiting for (0: none).
    rebuild_at: AtomicU64,
    /// The "Visible to" choice the menu last ticked.
    visible_to: Mutex<Option<VisibilityChoice>>,
    /// Watches the saved visibility for changes made elsewhere (held only).
    _watch: Mutex<Option<DirWatch>>,
    /// The devices linked at the last look ([`look_for_links`]): the menu
    /// is built on the main thread, which must not wait on the supervisor.
    linked: Mutex<Vec<LinkedDeviceView>>,
}

/// Start-up: open the window, or with `--background` do what closing it
/// would (to the tray or minimised; with "Keep running" off, open it).
pub fn start(app: &AppHandle, state: &AppState, in_background: bool) {
    app.manage(TrayShown {
        _watch: Mutex::new(follow_visibility(app, state)),
        ..TrayShown::default()
    });
    look_for_links(app);
    let handle = app.clone();
    app.listen_any(EVENT_CHANNEL, move |event| {
        if is_link_change(event.payload()) {
            look_for_links(&handle);
        }
        on_main(&handle, on_bridge_event);
    });
    let action = if in_background {
        background::close_action(state, false)
    } else {
        CloseAction::Exit
    };
    // Nothing runs yet, so there is no window to keep: straight to the tray.
    if matches!(action, CloseAction::CloseToTray | CloseAction::HideToTray)
        && show_tray(app, state).is_ok()
    {
        count_nearby(app);
        look_for_links(app);
        return;
    }
    let window = open_main(app);
    if action != CloseAction::Exit
        && let Some(window) = window
        && let Err(error) = window.minimize()
    {
        tracing::warn!(%error, "could not minimise the window");
    }
}

/// Unminimise, show and focus the main window, recreating it if it was
/// closed to the tray; the tray icon then hides. If the window cannot be
/// had, the tray icon stays (or comes back), so Carrova never vanishes.
pub fn open_main(app: &AppHandle) -> Option<WebviewWindow> {
    let window = match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => window,
        None => match build_main(app) {
            Ok(window) => window,
            Err(error) => {
                tracing::warn!(%error, "could not open the window");
                if let Some(state) = app.try_state::<AppState>() {
                    // Logged inside; nothing more to fall back on.
                    let _ = show_tray(app, &state);
                }
                return None;
            }
        },
    };
    // Only now that the window exists, and before it shows (a shown window
    // with the tray up reads as hidden while busy).
    if let Some(tray) = app.tray_by_id(MAIN_WINDOW)
        && let Err(error) = tray.set_visible(false)
    {
        tracing::warn!(%error, "could not hide the tray icon");
    }
    set_tray_shown(app, false);
    if let Err(error) = window.unminimize().and_then(|()| window.show()) {
        tracing::warn!(%error, "could not show the window");
        // Still hidden: bring the tray back, or nothing would reach the app.
        if let Some(state) = app.try_state::<AppState>() {
            // Logged inside; nothing more to fall back on.
            let _ = show_tray(app, &state);
        }
    } else if let Err(error) = window.set_focus() {
        tracing::warn!(%error, "could not bring the window to the front");
    }
    Some(window)
}

/// Closing the main window: to the tray (closed, or hidden while a move
/// runs), minimised, or quit.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    // Other windows (a call's) just close.
    if window.label() != MAIN_WINDOW {
        return;
    }
    let app = window.app_handle();
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let action = close_action(app, &state);
    let tray = matches!(action, CloseAction::CloseToTray | CloseAction::HideToTray)
        && show_tray(app, &state).is_ok();
    if tray {
        count_nearby(app);
        look_for_links(app);
    }
    // Closed, the tray keeps the app running (`on_run_event`).
    if (tray && action == CloseAction::CloseToTray) || action == CloseAction::Exit {
        return;
    }
    api.prevent_close();
    let hidden = if tray {
        window.hide()
    } else {
        window.minimize()
    };
    if let Err(error) = hidden {
        tracing::warn!(%error, "could not hide the window");
    }
}

/// On each bridge event while the tray shows: follow a move starting or
/// ending, and close a window hidden while one ran (window and tray both
/// up) once nothing runs, which decides anew.
fn on_bridge_event(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if !tray_shown(app) {
        return;
    }
    let busy = state.sessions.busy();
    if busy != tray_flags(app).is_some_and(|t| t.moving.load(Ordering::SeqCst)) {
        // Logged inside; the icon stays as it was.
        let _ = show_tray(app, &state);
    }
    // Not while busy, nor when "lean" is off and the window is kept.
    if close_action(app, &state) != CloseAction::CloseToTray {
        return;
    }
    if let Some(window) = app.get_webview_window(MAIN_WINDOW)
        && let Err(error) = window.close()
    {
        tracing::warn!(%error, "could not close the hidden window");
    }
}

/// Decide anew, on the main thread, whether a window hidden while work ran
/// closes now: for work that ends without a bridge event (an update install).
pub fn settle(app: &AppHandle) {
    on_main(app, on_bridge_event);
}

/// What closing the main window does now, an update install included.
fn close_action(app: &AppHandle, state: &AppState) -> CloseAction {
    let updating = app
        .try_state::<UpdateControl>()
        .is_some_and(|control| control.installing());
    background::close_action(state, updating)
}

/// Whether the bridge event `payload` is a link going up or down (the
/// tray's link items change).
fn is_link_change(payload: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(payload).is_ok_and(|event| {
        matches!(
            event["event"]["event"].as_str(),
            Some("link_up" | "link_down")
        )
    })
}

/// The last window closed: keep running while the tray icon is up. Quit
/// and restart pass an exit code and always go through.
pub fn on_run_event(app: &AppHandle, event: &RunEvent) {
    if let RunEvent::ExitRequested {
        code: None, api, ..
    } = event
        && tray_shown(app)
    {
        api.prevent_exit();
    }
}

fn build_main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == MAIN_WINDOW)
        .ok_or_else(|| tauri::Error::WindowNotFound)?;
    WebviewWindowBuilder::from_config(app, config)?.build()
}

/// Show the tray icon with the menu of the moment (or refresh its menu).
fn show_tray(app: &AppHandle, state: &AppState) -> tauri::Result<()> {
    let shown = set_menu(app, &background::tray_model(state)).and_then(|()| {
        app.tray_by_id(MAIN_WINDOW)
            .map_or(Ok(()), |tray| tray.set_visible(true))
    });
    set_tray_shown(app, shown.is_ok());
    if let Err(error) = &shown {
        tracing::warn!(%error, "could not show the tray icon");
    }
    shown
}

/// Look for devices nearby off the main thread, then show the count in the
/// tray menu (if it still shows).
fn count_nearby(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        let count = background::nearby_count(&state);
        if let Some(flags) = tray_flags(&app) {
            *flags.nearby.lock().unwrap_or_else(PoisonError::into_inner) = count;
        }
        on_main(&app, refresh_shown_tray);
    });
}

/// Look up the linked devices off the main thread, then show them in the
/// tray menu (if it still shows).
fn look_for_links(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        let linked = ecosystem::linked_now(&state);
        if let Some(flags) = tray_flags(&app) {
            *flags.linked.lock().unwrap_or_else(PoisonError::into_inner) = linked;
        }
        on_main(&app, refresh_shown_tray);
    });
}

/// Run `f` on the main thread, where the window and tray icon change
/// ([`open_main`] too): a "tray shows" check there holds until `f` is done,
/// so a tray hidden meanwhile is not shown again.
pub fn on_main(app: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || f(&handle)) {
        tracing::warn!(%error, "could not reach the main thread");
    }
}

/// Refresh the tray menu if the tray still shows (on the main thread, see
/// [`on_main`]).
pub fn refresh_shown_tray(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>()
        && tray_shown(app)
    {
        // Logged inside; the menu stays as it was.
        let _ = show_tray(app, &state);
    }
}

fn tray_flags(app: &AppHandle) -> Option<tauri::State<'_, TrayShown>> {
    app.try_state::<TrayShown>()
}

fn tray_shown(app: &AppHandle) -> bool {
    tray_flags(app).is_some_and(|t| t.shown.load(Ordering::SeqCst))
}

fn set_tray_shown(app: &AppHandle, shown: bool) {
    if let Some(flags) = tray_flags(app) {
        flags.shown.store(shown, Ordering::SeqCst);
    }
}

/// Rebuild the menu once "everyone" ends, so "Visible to" ticks the
/// choice then in force (once per deadline).
fn rebuild_when_everyone_ends(app: &AppHandle) {
    let (Some(state), Some(flags)) = (app.try_state::<AppState>(), tray_flags(app)) else {
        return;
    };
    let Some(until) = background::everyone_until(&state) else {
        return;
    };
    if flags.rebuild_at.swap(until, Ordering::SeqCst) == until {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // A second past the deadline, so it reads as over.
        let wait = until.saturating_sub(now_unix()).saturating_add(1);
        std::thread::sleep(Duration::from_secs(wait));
        on_main(&app, refresh_shown_tray);
    });
}

/// Rebuild the menu when the saved visibility changes outside the app (the
/// CLI), so "Visible to" ticks the choice in force. Not followed where the
/// platform cannot watch the state dir (logged).
fn follow_visibility(app: &AppHandle, state: &AppState) -> Option<DirWatch> {
    let handle = app.clone();
    let changed = Box::new(move || {
        on_main(&handle, |app| {
            let (Some(state), Some(flags)) = (app.try_state::<AppState>(), tray_flags(app)) else {
                return;
            };
            let ticked = *flags
                .visible_to
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if tray_shown(app) && ticked != Some(background::tray_model(&state).visible_to) {
                // Logged inside; the menu stays as it was.
                let _ = show_tray(app, &state);
            }
        });
    });
    state
        .platform
        .state_dir()
        .and_then(|dir| state.platform.watch_dirs(&[dir], changed))
        .inspect_err(|error| tracing::debug!(%error, "tray does not follow visibility changes"))
        .ok()
}

/// Show `model` in the tray, with the tray's own nearby count, call and
/// live share.
fn set_menu(app: &AppHandle, model: &TrayModel) -> tauri::Result<()> {
    let flags = tray_flags(app);
    let model = &TrayModel {
        nearby_count: flags
            .as_ref()
            .and_then(|f| *f.nearby.lock().unwrap_or_else(PoisonError::into_inner)),
        call: app
            .try_state::<LastCall>()
            .and_then(|last| last.running())
            .map(|call| TrayCall { muted: call.muted }),
        live: app
            .try_state::<Sharing>()
            .and_then(|sharing| sharing.peer())
            .map(|peer| TrayLive { peer }),
        ..model.clone()
    };
    let linked = flags
        .as_ref()
        .map(|f| {
            f.linked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        })
        .unwrap_or_default();
    let menu = menu(app, model, &linked)?;
    if let Some(flags) = flags {
        flags.moving.store(model.moving, Ordering::SeqCst);
        *flags
            .visible_to
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(model.visible_to);
    }
    if model.visible_to == VisibilityChoice::Everyone {
        rebuild_when_everyone_ends(app);
    }
    if let Some(tray) = app.tray_by_id(MAIN_WINDOW) {
        tray.set_tooltip(Some(tray_tooltip(model)))?;
        return tray.set_menu(Some(menu));
    }
    let mut tray = TrayIconBuilder::with_id(MAIN_WINDOW)
        .tooltip(tray_tooltip(model))
        .menu(&menu)
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()));
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app).map(drop)
}

fn menu(
    app: &AppHandle,
    model: &TrayModel,
    linked: &[LinkedDeviceView],
) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for item in tray_menu(model) {
        if item.separated {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        if item.children.is_empty() {
            menu.append(&*entry(app, &item)?)?;
            if item.id == "send" {
                append_link_items(app, &menu, linked)?;
            }
            continue;
        }
        let submenu = Submenu::with_id(app, item.id, label(&item), item.enabled)?;
        for child in &item.children {
            submenu.append(&*entry(app, child)?)?;
        }
        menu.append(&submenu)?;
    }
    Ok(menu)
}

/// After "Send files…": "Send clipboard to…" each linked device that takes
/// the clipboard, and "Ring <device>" for each that may be rung.
fn append_link_items(
    app: &AppHandle,
    menu: &Menu<tauri::Wry>,
    linked: &[LinkedDeviceView],
) -> tauri::Result<()> {
    let allowing = |feature| linked.iter().filter(move |d| d.allows(feature));
    if allowing(Feature::Clipboard).next().is_some() {
        let clip = Submenu::with_id(app, "send_clipboard", "Send clipboard to…", true)?;
        for device in allowing(Feature::Clipboard) {
            let id = format!("{CLIP_ITEM}{}", device.id);
            clip.append(&MenuItem::with_id(
                app,
                id,
                escaped(&device.name),
                true,
                None::<&str>,
            )?)?;
        }
        menu.append(&clip)?;
    }
    for device in allowing(Feature::Ring) {
        let id = format!("{RING_ITEM}{}", device.id);
        let label = escaped(&format!("Ring {}", device.name));
        menu.append(&MenuItem::with_id(app, id, label, true, None::<&str>)?)?;
    }
    Ok(())
}

/// The call's Mute (or Unmute) and End: sent to the phone off the main
/// thread. Returns whether `id` was one.
fn on_call_item(app: &AppHandle, id: &str) -> bool {
    if id != "call_mute" && id != "call_end" {
        return false;
    }
    let (Some(state), Some(call)) = (
        app.try_state::<AppState>(),
        app.try_state::<LastCall>().and_then(|last| last.running()),
    ) else {
        return true;
    };
    let action = if id == "call_end" {
        CallAction::End
    } else {
        CallAction::Mute { on: !call.muted }
    };
    let state = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = phone::phone_call(&state, call.device, action).await {
            tracing::warn!(%error, "a tray call action failed");
        }
    });
    true
}

/// "Stop sharing": end every screen session, off the main thread.
fn stop_screens(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let state = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = screen::stop_all_screens(&state).await {
            tracing::warn!(%error, "could not stop sharing the screen");
        }
    });
}

/// A plain or check menu item for `item`.
fn entry(app: &AppHandle, item: &TrayItem) -> tauri::Result<Box<dyn IsMenuItem<tauri::Wry>>> {
    Ok(match item.checked {
        Some(checked) => Box::new(CheckMenuItem::with_id(
            app,
            item.id,
            label(item),
            item.enabled,
            checked,
            None::<&str>,
        )?),
        None => Box::new(MenuItem::with_id(
            app,
            item.id,
            label(item),
            item.enabled,
            None::<&str>,
        )?),
    })
}

/// `item`'s label for a native menu.
fn label(item: &TrayItem) -> String {
    escaped(&item.label)
}

/// `text` for a native menu label: `&` marks a keyboard mnemonic there;
/// `&&` is a literal one.
fn escaped(text: &str) -> String {
    text.replace('&', "&&")
}

fn on_menu(app: &AppHandle, id: &str) {
    if on_link_item(app, id) || on_call_item(app, id) {
        return;
    }
    if let Some(choice) = tray_visibility(id) {
        set_visibility(app, choice);
        return;
    }
    match id {
        "open" => {
            open_main(app);
        }
        "nearby" => {
            // Asked before the window opens: one built now takes it at start.
            if let Some(state) = app.try_state::<AppState>() {
                devices::ask_nearby(&state);
            }
            open_main(app);
        }
        "send" => pick_and_send(app),
        "pause" => {
            let Some(state) = app.try_state::<AppState>() else {
                return;
            };
            match background::toggle_pause(&state) {
                Ok(model) => {
                    if let Err(error) = set_menu(app, &model) {
                        tracing::warn!(%error, "could not refresh the tray menu");
                    }
                }
                Err(error) => tracing::warn!(%error, "could not pause alerts"),
            }
        }
        "live_stop" => stop_screens(app),
        "quit" => app.exit(0),
        // `moving` and `live` are status lines; `review` and `decline` come with requests.
        _ => {}
    }
}

/// A "Send clipboard to" or "Ring" item: do it off the main thread.
/// Returns whether `id` was one.
fn on_link_item(app: &AppHandle, id: &str) -> bool {
    let (ring, device) = match (id.strip_prefix(CLIP_ITEM), id.strip_prefix(RING_ITEM)) {
        (Some(device), _) => (false, device),
        (_, Some(device)) => (true, device),
        _ => return false,
    };
    let (Some(state), Ok(device)) = (app.try_state::<AppState>(), device.parse::<DeviceId>())
    else {
        return true;
    };
    let state = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        let done = if ring {
            ecosystem::ring(&state, device).await
        } else {
            ecosystem::send_clipboard(&state, device).await
        };
        if let Err(error) = done {
            tracing::warn!(%error, "a tray link action failed");
            state.out.popup(POPUP_TITLE, &error.bridge().message);
        }
    });
    true
}

/// A "Visible to" choice: save it (the advert follows), then tick it.
fn set_visibility(app: &AppHandle, choice: VisibilityChoice) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if let Err(error) = devices::apply_visibility(&state, choice) {
        tracing::warn!(%error, "could not change who can see this computer");
    }
    if let Err(error) = set_menu(app, &background::tray_model(&state)) {
        tracing::warn!(%error, "could not refresh the tray menu");
    }
}

/// "Send files…": pick files, then open the window on a send of them
/// (through the same queue as file-manager sends).
fn pick_and_send(app: &AppHandle) {
    let handle = app.clone();
    app.dialog().file().pick_files(move |picked| {
        let paths: Vec<PathBuf> = picked
            .unwrap_or_default()
            .into_iter()
            .filter_map(|path| path.into_path().ok())
            .collect();
        if paths.is_empty() {
            return;
        }
        if let Some(state) = handle.try_state::<AppState>() {
            send_request::forward(&state, &paths);
        }
        on_main(&handle, |app| {
            open_main(app);
        });
    });
}
