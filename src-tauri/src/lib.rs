//! Ntfier - Desktop notification client for ntfy.
//!
//! This is the main entry point for the Tauri application. It handles:
//! - Application initialization and plugin setup
//! - Database and connection manager initialization
//! - System tray icon and menu configuration
//! - Startup synchronization of subscriptions and notifications
//!
//! # Startup Sequence
//! 1. Initialize database and managed state
//! 2. Set up system tray with menu
//! 3. Configure window close behavior (minimize to tray)
//! 4. Spawn async task for:
//!    - Syncing subscriptions from configured servers
//!    - Establishing WebSocket connections, which also catch up on missed messages

mod clock;
mod commands;
mod config;
mod db;
mod error;
mod events;
mod models;
mod services;

use db::Database;
use services::{ConnectionManager, SyncService, TrayManager};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    Manager,
};
use tauri_plugin_window_state::StateFlags;
use tauri_specta::Event as _;

/// The single source of truth for the command and event lists.
///
/// Feeds both the Tauri invoke handler and the TypeScript binding export, so a
/// command can never be registered with one and missing from the other.
fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    let builder = tauri_specta::Builder::<tauri::Wry>::new().events(events::all());
    builder.commands(tauri_specta::collect_commands![
        // Subscriptions
        commands::get_subscriptions,
        commands::add_subscription,
        commands::remove_subscription,
        commands::toggle_mute,
        // Notifications
        commands::get_notifications,
        commands::mark_as_read,
        commands::mark_all_as_read,
        commands::delete_notification,
        commands::set_notification_expanded,
        commands::run_action,
        commands::open_url,
        commands::load_attachment_image,
        commands::download_attachment,
        commands::get_unread_count,
        commands::get_total_unread_count,
        // Ignore rules
        commands::get_ignore_rules,
        commands::add_ignore_rule,
        commands::delete_ignore_rule,
        // Settings
        commands::get_settings,
        commands::add_server,
        commands::update_server,
        commands::get_server_statuses,
        commands::remove_server,
        commands::set_default_server,
        commands::set_minimize_to_tray,
        commands::set_start_minimized,
        commands::set_notification_method,
        commands::set_notification_force_display,
        commands::set_notification_show_actions,
        commands::set_notification_show_images,
        commands::set_notification_sound,
        commands::set_message_layout,
        commands::set_compact_view,
        commands::set_expand_new_messages,
        commands::set_delete_local_only,
        commands::set_sync_read,
        commands::set_connection_alert,
        commands::set_retention_max_age_days,
        commands::set_retention_max_per_subscription,
        commands::set_favorites_enabled,
        commands::set_notification_favorite,
        commands::get_favorite_notifications,
        // Sync
        commands::sync_subscriptions,
        // Update
        commands::check_for_update,
        commands::get_last_update_check,
        commands::install_update,
        commands::get_app_version,
        commands::get_app_version_display,
        // Windows
        commands::open_settings_window,
    ])
}

/// Generate TypeScript bindings for all commands and types.
///
/// This only runs in debug builds. If binding export fails, we want to
/// crash immediately to alert the developer.
#[cfg(debug_assertions)]
#[allow(clippy::expect_used)]
pub fn export_bindings() {
    use specta_typescript::Typescript;

    let bindings_path = "../ui/src/types/bindings.ts";

    specta_builder()
        .export(
            Typescript::default().header("// @ts-nocheck"),
            bindings_path,
        )
        .expect("Failed to export TypeScript bindings");

    println!("TypeScript bindings exported to {bindings_path}");
}

/// Main application entry point.
///
/// Initializes the Tauri application with all required plugins and state,
/// then starts the event loop.
///
/// # Panics
/// Panics if Tauri fails to initialize. This is the standard pattern for
/// Tauri applications - if the app can't start, there's nothing to recover.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[allow(clippy::expect_used)]
// The frame is tauri's generated context (embedded assets), built once at startup
#[allow(clippy::large_stack_frames)]
pub fn run() {
    // reqwest's `rustls-no-provider` panics on Client build unless a provider is already
    // installed, and tauri-plugin-updater's reqwest makes the same demand. Err only means
    // a provider is already installed, which is equally fine.
    // ring is deprecated for lacking post-quantum key exchange; aws-lc-rs would need cmake and NASM.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    // Export TypeScript bindings in debug mode
    #[cfg(debug_assertions)]
    export_bindings();

    let specta = specta_builder();
    let invoke_handler = specta.invoke_handler();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                // Restoring visibility would show the window despite start-minimized
                .with_state_flags(StateFlags::all() - StateFlags::VISIBLE)
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            specta.mount_events(app)?;

            // Initialize database
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let db_path = app_data_dir.join("ntfier.db");
            let db = Database::new(&db_path)?;
            app.manage(db);

            // Initialize connection manager
            let conn_manager = ConnectionManager::new(app.handle().clone());
            app.manage(conn_manager);

            // Initialize tray manager
            let tray_manager = TrayManager::new();
            app.manage(tray_manager);

            app.manage(services::LastUpdateCheck::default());

            // Logging in debug mode
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // Tray icon setup
            let show = MenuItem::with_id(app, "show", "Show", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &settings, &separator, &quit])?;

            let default_icon = app
                .default_window_icon()
                .ok_or("No default window icon configured")?
                .clone();

            let tray = TrayIconBuilder::new()
                .icon(default_icon)
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "settings" => {
                        // Building a window inside the menu handler deadlocks on Windows
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(e) = commands::show_settings_window(&app, None, false) {
                                log::error!("Failed to open settings window: {e}");
                            }
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        ..
                    } = event
                    {
                        let app_handle = tray.app_handle();

                        // Show and focus window
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                            // Notify frontend to scroll to top
                            let _ = events::WindowShown.emit(app_handle);
                        }
                    }
                })
                .build(app)
                // On Linux this needs a D-Bus session; run without the icon rather than not at all
                .inspect_err(|e| log::error!("No tray icon: {e}"))
                .ok();
            let has_tray = tray.is_some();

            // Handle window close - minimize to tray or close based on setting
            if let Some(window) = app.get_webview_window("main") {
                // Check if should start minimized
                let db: tauri::State<Database> = app.state();
                let start_minimized = db.get_start_minimized().unwrap_or(false);

                // Also check for --minimized command line argument (from autostart)
                let args: Vec<String> = std::env::args().collect();
                let has_minimized_arg = args.iter().any(|arg| arg == "--minimized");

                // Window starts hidden (visible: false in tauri.conf.json)
                // Only show it if not starting minimized (without a tray it couldn't be reopened)
                if !has_tray || (!start_minimized && !has_minimized_arg) {
                    let _ = window.show();
                    let _ = window.set_focus();
                }

                let win = window.clone();
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    let db: tauri::State<Database> = app_handle.state();
                    let minimize_to_tray = has_tray && db.get_minimize_to_tray().unwrap_or(true);

                    match event {
                        tauri::WindowEvent::CloseRequested { api, .. } => {
                            if minimize_to_tray {
                                // Prevent close and hide to tray
                                api.prevent_close();
                                let _ = win.hide();
                            }
                            // If minimize_to_tray is false, allow normal close
                        }
                        // Don't leave a process running with only the settings window
                        tauri::WindowEvent::Destroyed => app_handle.exit(0),
                        tauri::WindowEvent::Resized(_)
                            if minimize_to_tray && win.is_minimized().unwrap_or(false) =>
                        {
                            // Unminimize and hide to tray instead
                            let _ = win.unminimize();
                            let _ = win.hide();
                        }
                        _ => {}
                    }
                });
            }

            // Hourly housekeeping, first run at startup: old cached images and retention
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut hourly = tokio::time::interval(std::time::Duration::from_hours(1));
                loop {
                    hourly.tick().await;
                    services::image_cache::cleanup_old_images(24 * 60 * 60).await;
                    if let Err(e) = commands::run_retention(&handle) {
                        log::warn!("Retention failed: {e}");
                    }
                }
            });

            tauri::async_runtime::spawn(services::connection_alert::watch(app.handle().clone()));

            // Sync and connect on startup (deferred)
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                // Set up tray icon with custom icons
                let tray_manager: tauri::State<TrayManager> = handle.state();
                if let Some(tray) = tray {
                    tray_manager.set_tray_icon(tray).await;
                }

                // Load tray icons
                if let Err(e) = tray_manager.load_icons(&handle).await {
                    log::warn!("Failed to load tray icons: {e}");
                }

                // 1. Account sync for every server with a login (adds and removes topics)
                SyncService::sync_all_accounts(&handle).await;

                // Notify frontend that subscriptions are synced
                log::info!("Emitting subscriptions:synced event");
                let _ = events::SubscriptionsSynced.emit(&handle);

                // 2. Connect every subscription; each resumes from its cursor, so missed
                //    messages arrive as catch-up over the WebSocket
                let conn_manager: tauri::State<ConnectionManager> = handle.state();
                conn_manager.connect_all().await;

                // 3. Update tray icon based on unread count (force initial update)
                tray_manager.initial_refresh(&handle).await;

                // 4. Check for updates (non-blocking)
                if let Ok(Some(update_info)) =
                    services::UpdateService::check_for_update(&handle).await
                {
                    let _ = events::UpdateAvailable(update_info).emit(&handle);
                }
            });

            Ok(())
        })
        .invoke_handler(invoke_handler)
        .run(tauri::generate_context!())
        .expect("error while running Ntfier");
}
