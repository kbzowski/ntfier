use tauri::{AppHandle, Manager, State};

use crate::db::Database;
use crate::error::AppError;
use crate::models::{Notification, ServerConfig};
use crate::services::{read_sync, NtfyClient, TrayManager};

/// Helper to refresh tray icon after unread count changes
pub fn refresh_tray(app_handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let tray_manager: tauri::State<TrayManager> = app_handle.state();
        tray_manager.refresh_from_db(&app_handle).await;
    });
}

/// Opens a message's `click` URL (web and mail links only, like toasts and view actions).
#[tauri::command]
pub fn open_url(url: String) -> Result<(), AppError> {
    crate::services::url_opener::open_url(&url)
}

/// Runs an action button of a message (view, http or copy).
#[tauri::command]
pub async fn run_action(
    app_handle: AppHandle,
    notification_id: String,
    action_id: String,
) -> Result<(), AppError> {
    crate::services::actions::run_action(&app_handle, &notification_id, &action_id).await
}

#[tauri::command]
pub fn get_notifications(
    db: State<'_, Database>,
    subscription_id: String,
) -> Result<Vec<Notification>, AppError> {
    db.get_notifications_by_subscription(&subscription_id)
}

#[tauri::command]
pub fn mark_as_read(
    app_handle: AppHandle,
    db: State<'_, Database>,
    id: String,
) -> Result<(), AppError> {
    if db.mark_notification_read(&id)? {
        read_sync::message_read(&app_handle, &id);
    }
    refresh_tray(app_handle);
    Ok(())
}

/// Marks everything in these subscriptions as read. One call for "all topics", so the sync
/// to the server can keep to its limit.
#[tauri::command]
pub fn mark_all_as_read(
    app_handle: AppHandle,
    db: State<'_, Database>,
    subscription_ids: Vec<String>,
) -> Result<(), AppError> {
    let unread = read_sync::pick_unread(&db, &subscription_ids)?;
    for id in &subscription_ids {
        db.mark_all_notifications_read(id)?;
    }
    read_sync::send(&app_handle, unread);
    refresh_tray(app_handle);
    Ok(())
}

#[tauri::command]
pub async fn delete_notification(
    app_handle: AppHandle,
    db: State<'_, Database>,
    id: String,
) -> Result<(), AppError> {
    // Check if we should also delete remotely
    let delete_local_only = db.get_delete_local_only()?;
    if !delete_local_only {
        if let Some((Some(sequence_id), subscription_id)) = db.get_notification_meta(&id)? {
            // Look up subscription to get server_url and topic
            if let Some(subscription) = db.get_subscription_by_id(&subscription_id)? {
                // Find credentials for this server
                let server = db.get_server(&subscription.server_url)?;
                let auth = server.as_ref().and_then(ServerConfig::auth_header);
                let headers = server.map(|s| s.header_map()).unwrap_or_default();

                match NtfyClient::new(headers) {
                    Ok(client) => {
                        if let Err(e) = client
                            .delete_message(
                                &subscription.server_url,
                                &subscription.topic,
                                &sequence_id,
                                auth.as_deref(),
                            )
                            .await
                        {
                            log::warn!("Failed to delete message remotely: {e}");
                        }
                    }
                    Err(e) => {
                        log::warn!("Failed to create HTTP client for remote delete: {e}");
                    }
                }
            }
        }
    }

    // Always delete locally
    db.delete_notification(&id)?;
    refresh_tray(app_handle);
    Ok(())
}

#[tauri::command]
pub fn set_notification_favorite(
    db: State<'_, Database>,
    id: String,
    favorite: bool,
) -> Result<(), AppError> {
    db.set_notification_favorite(&id, favorite)
}

#[tauri::command]
pub fn get_favorite_notifications(db: State<'_, Database>) -> Result<Vec<Notification>, AppError> {
    db.get_favorite_notifications()
}

#[tauri::command]
pub fn set_notification_expanded(
    db: State<'_, Database>,
    id: String,
    expanded: bool,
) -> Result<(), AppError> {
    db.set_notification_expanded(&id, expanded)
}

#[tauri::command]
pub fn get_unread_count(db: State<'_, Database>, subscription_id: String) -> Result<i32, AppError> {
    db.get_unread_count(&subscription_id)
}

#[tauri::command]
pub fn get_total_unread_count(db: State<'_, Database>) -> Result<i32, AppError> {
    db.get_total_unread_count()
}
