//! Application settings and server configuration.

use serde::{Deserialize, Serialize};
use specta::Type;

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
            retention_max_age_days: None,
            retention_max_per_subscription: None,
            favorites_enabled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_layout_survives_storage() {
        for layout in MessageLayout::ALL {
            assert_eq!(MessageLayout::from_stored(layout.as_str()), layout);
        }
        assert_eq!(MessageLayout::from_stored("gone"), MessageLayout::Cards);
    }
}
