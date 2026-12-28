use tauri::{AppHandle, State};

use crate::db::Database;
use crate::error::AppError;
use crate::models::{ServerConfig, Subscription};
use crate::services::{NtfyClient, SyncService};

/// Manual sync for one server: account sync, then a poll of each of its subscriptions.
/// Returns the server's subscriptions afterwards.
#[tauri::command]
pub async fn sync_subscriptions(
    app_handle: AppHandle,
    db: State<'_, Database>,
    server_url: String,
) -> Result<Vec<Subscription>, AppError> {
    SyncService::sync_account(&app_handle, &server_url).await?;

    let server = db.get_server(&server_url)?;
    let auth = server.as_ref().and_then(ServerConfig::auth_header);
    let headers = server.map(|s| s.header_map()).unwrap_or_default();
    let subs: Vec<Subscription> = db
        .get_all_subscriptions()?
        .into_iter()
        .filter(|s| s.server_url == server_url)
        .collect();

    let client = NtfyClient::new(headers)?;
    for sub in &subs {
        SyncService::poll_subscription(&app_handle, &client, sub, auth.as_deref()).await;
    }
    Ok(subs)
}
