//! Application settings and server configuration.

use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashSet;
use url::Url;

use crate::error::AppError;

/// Notification display method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum NotificationDisplayMethod {
    /// Standard cross-platform notifications (may be suppressed by Focus Assist).
    #[default]
    Native,
    /// Windows-specific enhanced notifications with action buttons and force display.
    WindowsEnhanced,
}

/// How the message list is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum MessageLayout {
    /// A bordered card per message.
    #[default]
    Cards,
    /// Cards with a header strip for the topic, priority and time.
    Tickets,
    /// Cards filled with a priority color until they are read.
    Notes,
    /// Flat rows with the time on the left, grouped by day.
    Logbook,
    /// One line per message, expanded on click.
    Inbox,
    /// Consecutive messages of a topic grouped under its name.
    Chat,
}

impl MessageLayout {
    const ALL: [Self; 6] = [
        Self::Cards,
        Self::Tickets,
        Self::Notes,
        Self::Logbook,
        Self::Inbox,
        Self::Chat,
    ];

    /// The value stored in the settings table.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cards => "cards",
            Self::Tickets => "tickets",
            Self::Notes => "notes",
            Self::Logbook => "logbook",
            Self::Inbox => "inbox",
            Self::Chat => "chat",
        }
    }

    /// Reads a stored value; an unknown one falls back to the default.
    pub fn from_stored(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|layout| layout.as_str() == value)
            .unwrap_or_default()
    }
}

/// A custom HTTP header, e.g. for a proxy in front of the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}

/// Headers the connection itself sets.
const RESERVED_HEADERS: [&str; 6] = [
    "host",
    "connection",
    "upgrade",
    "content-length",
    "content-type",
    "transfer-encoding",
];

/// Configuration for a single ntfy server.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    pub url: String,
    /// Set for a username + password login.
    pub username: Option<String>,
    pub password: Option<String>,
    /// Access token (`tk_...`), used when there's no username.
    #[serde(default)]
    pub token: Option<String>,
    pub is_default: bool,
    /// Sent with every request to this server, and to no other host.
    #[serde(default)]
    pub headers: Vec<HttpHeader>,
}

impl ServerConfig {
    /// The `Authorization` header value for this server's credential, if it has one.
    pub fn auth_header(&self) -> Option<String> {
        use base64::{engine::general_purpose::STANDARD, Engine};

        let nonempty = |s: &Option<String>| s.clone().filter(|v| !v.is_empty());
        match (nonempty(&self.username), nonempty(&self.password)) {
            (Some(user), Some(pass)) => Some(format!(
                "Basic {}",
                STANDARD.encode(format!("{user}:{pass}"))
            )),
            (Some(_), None) => None,
            (None, _) => nonempty(&self.token).map(|t| format!("Bearer {t}")),
        }
    }

    /// Checks the custom headers before they're saved.
    pub fn validate_headers(&self) -> Result<(), AppError> {
        let mut seen = HashSet::new();
        for header in &self.headers {
            let invalid =
                |why: &str| AppError::Validation(format!("Header {}: {why}", header.name));
            let name = HeaderName::from_bytes(header.name.as_bytes())
                .map_err(|_| invalid("this isn't a valid header name"))?;
            HeaderValue::from_str(&header.value)
                .map_err(|_| invalid("the value has characters a header can't have"))?;
            if RESERVED_HEADERS.contains(&name.as_str())
                || name.as_str().starts_with("sec-websocket-")
            {
                return Err(invalid("this one is set by the connection itself"));
            }
            if name == AUTHORIZATION && self.auth_header().is_some() {
                return Err(invalid("the server's login already uses it"));
            }
            if !seen.insert(name) {
                return Err(invalid("it's listed twice"));
            }
        }
        Ok(())
    }

    /// The custom headers, ready to send.
    pub fn header_map(&self) -> HeaderMap {
        self.headers
            .iter()
            .filter_map(|h| {
                let mut value = HeaderValue::from_str(&h.value).ok()?;
                value.set_sensitive(true);
                Some((HeaderName::from_bytes(h.name.as_bytes()).ok()?, value))
            })
            .collect()
    }

    /// Whether the URL is one of this server's own attachment files.
    pub fn hosts_file(&self, url: &str) -> bool {
        // Parsed first, so `/file/../` can't point it at another path
        Url::parse(url).is_ok_and(|u| u.as_str().starts_with(&format!("{}/file/", self.url)))
    }
}

/// Notification-specific settings.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSettings {
    /// Notification display method.
    #[serde(default)]
    pub notification_method: NotificationDisplayMethod,
    /// Force display even when Focus Assist is on (Windows Enhanced only).
    #[serde(default)]
    pub notification_force_display: bool,
    /// Show action buttons in notification (Windows Enhanced only).
    #[serde(default = "default_true")]
    pub notification_show_actions: bool,
    /// Show images in notification (Windows Enhanced only).
    #[serde(default = "default_true")]
    pub notification_show_images: bool,
    /// Play notification sound.
    #[serde(default = "default_true")]
    pub notification_sound: bool,
}

/// Application-wide settings.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// Configured ntfy servers.
    pub servers: Vec<ServerConfig>,
    /// URL of the default server for new subscriptions.
    pub default_server: String,
    /// Minimize to tray instead of closing.
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    /// Start application minimized to tray.
    #[serde(default)]
    pub start_minimized: bool,
    /// Notification display method.
    #[serde(default)]
    pub notification_method: NotificationDisplayMethod,
    /// Force display even when Focus Assist is on (Windows Enhanced only).
    #[serde(default)]
    pub notification_force_display: bool,
    /// Show action buttons in notification (Windows Enhanced only).
    #[serde(default = "default_true")]
    pub notification_show_actions: bool,
    /// Show images in notification (Windows Enhanced only).
    #[serde(default = "default_true")]
    pub notification_show_images: bool,
    /// Play notification sound.
    #[serde(default = "default_true")]
    pub notification_sound: bool,
    /// How the message list is drawn.
    #[serde(default)]
    pub message_layout: MessageLayout,
    /// Show messages in collapsed accordion style.
    #[serde(default)]
    pub compact_view: bool,
    /// Automatically expand newly received messages (when compact view is enabled).
    #[serde(default = "default_true")]
    pub expand_new_messages: bool,
    /// Delete notifications only locally (when disabled, also deletes from ntfy server).
    #[serde(default = "default_true")]
    pub delete_local_only: bool,
    /// Also mark messages read on the server, so other devices clear them.
    #[serde(default)]
    pub sync_read: bool,
    /// Show a notification when a server has been unreachable for a while.
    #[serde(default)]
    pub connection_alert: bool,
    /// Retention: remove notifications older than this many days (`None` = off).
    #[serde(default)]
    pub retention_max_age_days: Option<u32>,
    /// Retention: keep at most this many non-favorite notifications per subscription (`None` = off).
    #[serde(default)]
    pub retention_max_per_subscription: Option<u32>,
    /// Enable favorites feature (star icon on notifications).
    #[serde(default)]
    pub favorites_enabled: bool,
}

const fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            servers: vec![ServerConfig {
                url: "https://ntfy.sh".to_string(),
                username: None,
                password: None,
                token: None,
                is_default: true,
                headers: vec![],
            }],
            default_server: "https://ntfy.sh".to_string(),
            minimize_to_tray: true,
            start_minimized: false,
            notification_method: NotificationDisplayMethod::Native,
            notification_force_display: false,
            notification_show_actions: true,
            notification_show_images: true,
            notification_sound: true,
            message_layout: MessageLayout::Cards,
            compact_view: false,
            expand_new_messages: true,
            delete_local_only: true,
            sync_read: false,
            connection_alert: false,
            retention_max_age_days: None,
            retention_max_per_subscription: None,
            favorites_enabled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(token: Option<&str>, headers: &[(&str, &str)]) -> ServerConfig {
        ServerConfig {
            url: "https://ntfy.example".to_string(),
            username: None,
            password: None,
            token: token.map(str::to_string),
            is_default: false,
            headers: headers
                .iter()
                .map(|(name, value)| HttpHeader {
                    name: (*name).to_string(),
                    value: (*value).to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn rejects_headers_that_cannot_be_sent() {
        let ok =
            |token, headers: &[(&str, &str)]| server(token, headers).validate_headers().is_ok();
        assert!(ok(
            Some("tk"),
            &[("CF-Access-Client-Id", "a"), ("X-B", "b")]
        ));
        assert!(!ok(None, &[("Bad Name", "a")]));
        assert!(!ok(None, &[("X-A", "a\r\nX-B: b")]));
        assert!(!ok(None, &[("Host", "a")]));
        assert!(!ok(None, &[("Sec-WebSocket-Key", "a")]));
        assert!(!ok(None, &[("X-A", "a"), ("x-a", "b")]));
        // Free for the proxy only when the login doesn't need it
        assert!(ok(None, &[("Authorization", "Basic x")]));
        assert!(!ok(Some("tk"), &[("Authorization", "Basic x")]));
    }

    #[test]
    fn only_own_files_count_as_hosted() {
        let s = server(None, &[]);
        assert!(s.hosts_file("https://ntfy.example/file/a.png"));
        for url in [
            "https://ntfy.example/file/../admin",
            "https://ntfy.example/file/%2e%2e/admin",
            "https://ntfy.example.evil.com/file/a.png",
            "https://ntfy.example@evil.com/file/a.png",
            "http://ntfy.example/file/a.png",
        ] {
            assert!(!s.hosts_file(url), "{url}");
        }
    }

    #[test]
    fn message_layout_survives_storage() {
        for layout in MessageLayout::ALL {
            assert_eq!(MessageLayout::from_stored(layout.as_str()), layout);
        }
        assert_eq!(MessageLayout::from_stored("gone"), MessageLayout::Cards);
    }
}
