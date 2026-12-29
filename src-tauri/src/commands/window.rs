//! The settings window: one get-or-create shared by the gear, the tray and the banner.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::error::AppError;
use crate::events::{EditServer, ShowUpdate};
use tauri_specta::Event as _;

pub const SETTINGS_WINDOW_LABEL: &str = "settings";

/// Raises the settings window, or builds it if it isn't open.
///
/// `edit_server_url` and `show_update` go in the route query of a new window, or in
/// a `settings:edit-server` / `settings:show-update` event to an open one. Building a window
/// deadlocks on Windows when called from a sync command or event handler, so call
/// this from an async command or `tauri::async_runtime::spawn`.
pub fn show_settings_window(
    app: &AppHandle,
    edit_server_url: Option<&str>,
    show_update: bool,
) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        window.unminimize()?;
        window.show()?;
        if let Some(url) = edit_server_url {
            EditServer(url.to_string()).emit_to(app, SETTINGS_WINDOW_LABEL)?;
        } else if show_update {
            ShowUpdate.emit_to(app, SETTINGS_WINDOW_LABEL)?;
        }
        return window.set_focus();
    }

    let mut route = "settings".to_string();
    if let Some(url) = edit_server_url {
        route.push_str("?editServer=");
        route.extend(url::form_urlencoded::byte_serialize(url.as_bytes()));
    } else if show_update {
        route.push_str("?showUpdate=true");
    }

    // No parent: non-modal, with its own taskbar button. Window-state restores
    // the saved position and size over `center()` after the first open.
    WebviewWindowBuilder::new(app, SETTINGS_WINDOW_LABEL, WebviewUrl::App(route.into()))
        .title("Ntfier – Settings")
        .inner_size(720.0, 600.0)
        .min_inner_size(480.0, 400.0)
        .resizable(true)
        .center()
        .build()?;
    Ok(())
}

/// Opens the settings window, or raises it if it's already open.
#[tauri::command]
pub async fn open_settings_window(
    app: AppHandle,
    edit_server_url: Option<String>,
    show_update: bool,
) -> Result<(), AppError> {
    show_settings_window(&app, edit_server_url.as_deref(), show_update)
        .map_err(|e| AppError::Window(e.to_string()))
}
