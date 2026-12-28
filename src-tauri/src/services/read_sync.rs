//! Tells the server which messages were read here, so the user's other devices clear them.
//!
//! Best effort, behind the `sync_read` setting: a message is read locally either way.

use std::collections::BTreeMap;

use tauri::{AppHandle, Manager};

use crate::db::Database;
use crate::error::AppError;
use crate::models::{ServerConfig, ServerStatus};
use crate::services::{ConnectionManager, NtfyClient};

/// How many messages one "mark all as read" sends per server.
///
/// ntfy has no bulk clear, and each clear counts as a published message against the daily
/// limit (250 on a free ntfy.sh account), so a long list could use it all up.
/// shortcut: older messages stay unread elsewhere; lift it when ntfy gets a bulk clear.
const MARK_ALL_LIMIT: usize = 20;

/// Messages to clear, by server URL.
pub type Unread = BTreeMap<String, Vec<Message>>;

pub struct Message {
    subscription_id: String,
    topic: String,
    sequence_id: String,
}

/// Picks what "mark all as read" sends for these subscriptions. Call it before marking them.
pub fn pick_unread(db: &Database, subscription_ids: &[String]) -> Result<Unread, AppError> {
    let mut unread = Unread::new();
    if !db.get_sync_read()? {
        return Ok(unread);
    }
    let mut servers: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for sub in db.get_all_subscriptions()? {
        if subscription_ids.contains(&sub.id) {
            servers.entry(sub.server_url.clone()).or_default().push(sub);
        }
    }
    for (url, subs) in servers {
        let ids: Vec<String> = subs.iter().map(|s| s.id.clone()).collect();
        let messages = db
            .get_unread_sequences(&ids, MARK_ALL_LIMIT)?
            .into_iter()
            .filter_map(|(subscription_id, sequence_id)| {
                let topic = subs.iter().find(|s| s.id == subscription_id)?.topic.clone();
                Some(Message {
                    subscription_id,
                    topic,
                    sequence_id,
                })
            })
            .collect();
        unread.insert(url, messages);
    }
    Ok(unread)
}

/// Sends one message that was just read here.
pub fn message_read(app: &AppHandle, notification_id: &str) {
    match find_message(&app.state::<Database>(), notification_id) {
        Ok(Some((url, message))) => send(app, Unread::from([(url, vec![message])])),
        Ok(None) => {}
        Err(e) => log::warn!("Can't sync the read state: {e}"),
    }
}

fn find_message(
    db: &Database,
    notification_id: &str,
) -> Result<Option<(String, Message)>, AppError> {
    if !db.get_sync_read()? {
        return Ok(None);
    }
    let Some((Some(sequence_id), subscription_id)) = db.get_notification_meta(notification_id)?
    else {
        return Ok(None);
    };
    Ok(db.get_subscription_by_id(&subscription_id)?.map(|sub| {
        let message = Message {
            subscription_id,
            topic: sub.topic,
            sequence_id,
        };
        (sub.server_url, message)
    }))
}

/// Sends the messages in the background, one after another.
pub fn send(app: &AppHandle, unread: Unread) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for (url, messages) in unread {
            if let Err(e) = send_to_server(&app, &url, &messages).await {
                log::warn!("Can't sync the read state to {url}: {e}");
            }
        }
    });
}

async fn send_to_server(app: &AppHandle, url: &str, messages: &[Message]) -> Result<(), AppError> {
    let db: tauri::State<Database> = app.state();
    let conn_manager: tauri::State<ConnectionManager> = app.state();
    // Blocked, e.g. for a bad login: trying that again gets the IP banned
    if conn_manager
        .server_statuses()
        .await
        .iter()
        .any(|s| s.url == url)
    {
        return Ok(());
    }

    let server = db.get_server(url)?;
    let auth = server.as_ref().and_then(ServerConfig::auth_header);
    let client = NtfyClient::new(server.map(|s| s.header_map()).unwrap_or_default())?;
    let mut no_access: Vec<&str> = Vec::new();
    for message in messages {
        let topic = message.topic.as_str();
        // A clear covers every version up to now, so not when a newer, unread one came in
        if no_access.contains(&topic)
            || db.is_sequence_unread(&message.subscription_id, &message.sequence_id)?
        {
            continue;
        }
        match client
            .clear_message(url, topic, &message.sequence_id, auth.as_deref())
            .await
        {
            Ok(()) => {}
            // Read-only topic: the server's other topics may still work
            Err(AppError::Forbidden(_)) => no_access.push(topic),
            Err(e) => {
                if matches!(e, AppError::Auth(_)) {
                    conn_manager
                        .block_server(url, ServerStatus::NeedsCredentials)
                        .await;
                }
                return Err(e);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{db_with_sub, notification};
    use crate::models::CreateSubscription;

    #[test]
    fn mark_all_is_limited_per_server_not_per_topic() {
        let (db, first) = db_with_sub();
        let mut ids = vec![first];
        for (server_url, topic) in [("https://ntfy.sh", "b"), ("https://other.example", "c")] {
            let sub = db.create_subscription(CreateSubscription {
                topic: topic.to_string(),
                server_url: server_url.to_string(),
                display_name: None,
            });
            ids.push(sub.unwrap().id);
        }
        for id in &ids {
            for time in 0..15 {
                let ntfy_id = format!("{id}{time}");
                db.insert_notification_with_ntfy_id(&notification(id, time), &ntfy_id, &ntfy_id)
                    .unwrap();
            }
        }

        assert!(pick_unread(&db, &ids).unwrap().is_empty(), "off by default");
        db.set_setting("sync_read", "true").unwrap();
        let unread = pick_unread(&db, &ids).unwrap();
        assert_eq!(unread["https://ntfy.sh"].len(), MARK_ALL_LIMIT);
        assert_eq!(unread["https://other.example"].len(), 15);
        assert!(unread["https://other.example"]
            .iter()
            .all(|m| m.topic == "c"));
    }
}
