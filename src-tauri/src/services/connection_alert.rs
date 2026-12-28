//! Warns once when a server has had no open connection for a while, so missed messages don't
//! go unnoticed. Behind the `connection_alert` setting.

use std::collections::{BTreeSet, HashMap};
use std::net::UdpSocket;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::db::Database;
use crate::error::AppError;
use crate::services::ConnectionManager;

const CHECK_INTERVAL: Duration = Duration::from_secs(60);
/// Checks in a row without a connection before the alert, so about as many minutes.
const ALERT_AFTER_CHECKS: u32 = 15;

/// The open connections of each server, by server URL.
#[derive(Clone, Default)]
pub struct ServerLinks(Arc<Mutex<HashMap<String, Link>>>);

#[derive(Default)]
struct Link {
    open: usize,
    /// Counted in checks, not clock time: a night in sleep mode is no outage.
    checks_down: u32,
    alerted: bool,
}

/// Counts as one open connection until dropped.
pub struct OpenLink {
    links: ServerLinks,
    url: String,
}

impl Drop for OpenLink {
    fn drop(&mut self) {
        if let Some(link) = self.links.lock().get_mut(&self.url) {
            link.open = link.open.saturating_sub(1);
        }
    }
}

impl ServerLinks {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Link>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records an open connection, which also ends the server's outage.
    pub fn open(&self, url: &str) -> OpenLink {
        let mut links = self.lock();
        let link = links.entry(url.to_string()).or_default();
        link.open += 1;
        link.checks_down = 0;
        link.alerted = false;
        OpenLink {
            links: self.clone(),
            url: url.to_string(),
        }
    }

    /// Runs one check over the servers that should be connected and returns those to warn
    /// about now. While this computer is offline, no outage gets longer.
    fn check(&self, servers: &BTreeSet<String>, has_network: impl Fn() -> bool) -> Vec<String> {
        let mut links = self.lock();
        links.retain(|url, link| link.open > 0 || servers.contains(url));
        if !links.values().any(|l| l.open > 0) && !has_network() {
            return Vec::new();
        }

        let mut due = Vec::new();
        for url in servers {
            let link = links.entry(url.clone()).or_default();
            if link.open > 0 || link.alerted {
                continue;
            }
            link.checks_down += 1;
            if link.checks_down >= ALERT_AFTER_CHECKS {
                link.alerted = true;
                due.push(url.clone());
            }
        }
        due
    }
}

/// Whether this computer has a route to the internet. Connecting a UDP socket only picks a
/// route; nothing is sent.
/// shortcut: a router without internet still counts as online; ask the OS for its
/// connectivity state if that gives false alerts.
fn has_network() -> bool {
    [
        ("0.0.0.0:0", "1.1.1.1:53"),
        ("[::]:0", "[2606:4700:4700::1111]:53"),
    ]
    .iter()
    .any(|(local, remote)| UdpSocket::bind(local).is_ok_and(|s| s.connect(remote).is_ok()))
}

/// Checks the servers every minute for as long as the app runs.
pub async fn watch(app: AppHandle) {
    loop {
        // A sleep, not an interval: that would make up for the checks missed in sleep mode
        tokio::time::sleep(CHECK_INTERVAL).await;
        if let Err(e) = check_servers(&app) {
            log::warn!("Connection check failed: {e}");
        }
    }
}

fn check_servers(app: &AppHandle) -> Result<(), AppError> {
    let db: tauri::State<Database> = app.state();
    if !db.get_connection_alert()? {
        return Ok(());
    }
    let servers = db
        .get_all_subscriptions()?
        .into_iter()
        .map(|s| s.server_url)
        .collect();
    let conn_manager: tauri::State<ConnectionManager> = app.state();
    for url in conn_manager.links().check(&servers, has_network) {
        log::warn!("No connection to {url} for {ALERT_AFTER_CHECKS} minutes");
        let shown = app
            .notification()
            .builder()
            .title("No connection to the server")
            .body(format!(
                "ntfier hasn't been connected to {url} for {ALERT_AFTER_CHECKS} minutes. New messages won't show up until it reconnects."
            ))
            .show();
        if let Err(e) = shown {
            log::error!("Couldn't show the connection alert: {e}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "https://a.example";
    const B: &str = "https://b.example";
    const NONE: [&str; 0] = [];

    fn run(links: &ServerLinks, urls: &[&str], checks: u32, network: bool) -> Vec<String> {
        let servers = urls.iter().map(ToString::to_string).collect();
        (0..checks)
            .flat_map(|_| links.check(&servers, || network))
            .collect()
    }

    #[test]
    fn warns_once_per_outage() {
        let links = ServerLinks::default();
        assert_eq!(run(&links, &[A], ALERT_AFTER_CHECKS - 1, true), NONE);
        assert_eq!(run(&links, &[A], 100, true), [A]);

        // Reconnecting ends the outage; the next one warns again
        drop(links.open(A));
        assert_eq!(run(&links, &[A], ALERT_AFTER_CHECKS - 1, true), NONE);
        assert_eq!(run(&links, &[A], 1, true), [A]);
    }

    #[test]
    fn one_open_topic_keeps_the_server_connected() {
        let links = ServerLinks::default();
        let first = links.open(A);
        let second = links.open(A);
        drop(first);
        assert_eq!(run(&links, &[A], 100, true), NONE);
        drop(second);
        assert_eq!(run(&links, &[A], 100, true), [A]);
    }

    #[test]
    fn being_offline_is_not_an_outage() {
        let links = ServerLinks::default();
        assert_eq!(run(&links, &[A, B], 100, false), NONE);

        // An open connection proves there is a network, e.g. to a server on the LAN
        let _open = links.open(B);
        assert_eq!(run(&links, &[A, B], 100, false), [A]);
    }

    #[test]
    fn a_server_without_topics_is_forgotten() {
        let links = ServerLinks::default();
        run(&links, &[A], ALERT_AFTER_CHECKS - 1, true);
        run(&links, &[], 1, true);
        assert_eq!(run(&links, &[A], 1, true), NONE);
    }
}
