//! Settings-related database queries.

use diesel::prelude::*;

use crate::db::connection::Database;
use crate::db::models::SettingRow;
use crate::db::schema::settings;
use crate::error::AppError;
use crate::models::{AppSettings, MessageLayout, NotificationDisplayMethod, NotificationSettings};

impl Database {
    /// Gets a string setting with a default fallback.
    fn get_setting_string(&self, key: &str, default: &str) -> Result<String, AppError> {
        let mut conn = self.conn()?;

        let result: Option<String> = settings::table
            .filter(settings::key.eq(key))
            .select(settings::value)
            .first(&mut *conn)
            .optional()?;

        Ok(result.unwrap_or_else(|| default.to_string()))
    }

    /// Gets a boolean setting with a default fallback.
    fn get_setting_bool(&self, key: &str, default: bool) -> Result<bool, AppError> {
        let mut conn = self.conn()?;

        let result: Option<String> = settings::table
            .filter(settings::key.eq(key))
            .select(settings::value)
            .first(&mut *conn)
            .optional()?;

        Ok(result.map_or(default, |v| v == "true"))
    }

    /// Gets an optional positive limit; `None` (absent, empty or zero) means off.
    fn get_setting_limit(&self, key: &str) -> Result<Option<u32>, AppError> {
        Ok(self
            .get_setting_string(key, "")?
            .parse()
            .ok()
            .filter(|limit| *limit > 0))
    }

    /// Gets notification-specific settings only (does not fetch server credentials).
    /// Use this when displaying notifications to avoid unnecessary credential lookups.
    pub fn get_notification_settings(&self) -> Result<NotificationSettings, AppError> {
        let notification_method_str = self.get_setting_string("notification_method", "native")?;
        let notification_method = match notification_method_str.as_str() {
            "windows_enhanced" => NotificationDisplayMethod::WindowsEnhanced,
            _ => NotificationDisplayMethod::Native,
        };
        let notification_force_display =
            self.get_setting_bool("notification_force_display", false)?;
        let notification_show_actions = self.get_setting_bool("notification_show_actions", true)?;
        let notification_show_images = self.get_setting_bool("notification_show_images", true)?;
        let notification_sound = self.get_setting_bool("notification_sound", true)?;

        Ok(NotificationSettings {
            notification_method,
            notification_force_display,
            notification_show_actions,
            notification_show_images,
            notification_sound,
        })
    }

    /// Gets the `start_minimized` setting.
    pub fn get_start_minimized(&self) -> Result<bool, AppError> {
        self.get_setting_bool("start_minimized", false)
    }

    /// Gets the `minimize_to_tray` setting.
    pub fn get_minimize_to_tray(&self) -> Result<bool, AppError> {
        self.get_setting_bool("minimize_to_tray", true)
    }

    /// Gets the `delete_local_only` setting.
    pub fn get_delete_local_only(&self) -> Result<bool, AppError> {
        self.get_setting_bool("delete_local_only", true)
    }

    /// Gets the `sync_read` setting.
    pub fn get_sync_read(&self) -> Result<bool, AppError> {
        self.get_setting_bool("sync_read", false)
    }

    /// Gets the `connection_alert` setting.
    pub fn get_connection_alert(&self) -> Result<bool, AppError> {
        self.get_setting_bool("connection_alert", false)
    }

    /// Gets the retention age limit in days; `None` means off.
    pub fn get_retention_max_age_days(&self) -> Result<Option<u32>, AppError> {
        self.get_setting_limit("retention_max_age_days")
    }

    /// Gets the retention count limit per subscription; `None` means off.
    pub fn get_retention_max_per_subscription(&self) -> Result<Option<u32>, AppError> {
        self.get_setting_limit("retention_max_per_subscription")
    }

    /// Gets all application settings.
    pub fn get_settings(&self) -> Result<AppSettings, AppError> {
        let minimize_to_tray = self.get_setting_bool("minimize_to_tray", true)?;
        let start_minimized = self.get_setting_bool("start_minimized", false)?;

        // Notification settings
        let notification_method_str = self.get_setting_string("notification_method", "native")?;
        let notification_method = match notification_method_str.as_str() {
            "windows_enhanced" => NotificationDisplayMethod::WindowsEnhanced,
            _ => NotificationDisplayMethod::Native,
        };
        let notification_force_display =
            self.get_setting_bool("notification_force_display", false)?;
        let notification_show_actions = self.get_setting_bool("notification_show_actions", true)?;
        let notification_show_images = self.get_setting_bool("notification_show_images", true)?;
        let notification_sound = self.get_setting_bool("notification_sound", true)?;

        // Message display settings
        let message_layout =
            MessageLayout::from_stored(&self.get_setting_string("message_layout", "")?);
        let compact_view = self.get_setting_bool("compact_view", false)?;
        let expand_new_messages = self.get_setting_bool("expand_new_messages", true)?;

        // Deletion settings
        let delete_local_only = self.get_setting_bool("delete_local_only", true)?;
        let sync_read = self.get_sync_read()?;
        let connection_alert = self.get_connection_alert()?;
        let retention_max_age_days = self.get_retention_max_age_days()?;
        let retention_max_per_subscription = self.get_retention_max_per_subscription()?;

        // Favorites settings
        let favorites_enabled = self.get_setting_bool("favorites_enabled", false)?;

        let servers = self.get_servers_with_credentials()?;
        let default_server = self.get_default_server_url()?;

        Ok(AppSettings {
            servers,
            default_server,
            minimize_to_tray,
            start_minimized,
            notification_method,
            notification_force_display,
            notification_show_actions,
            notification_show_images,
            notification_sound,
            message_layout,
            compact_view,
            expand_new_messages,
            delete_local_only,
            sync_read,
            connection_alert,
            retention_max_age_days,
            retention_max_per_subscription,
            favorites_enabled,
        })
    }

    /// Sets a setting value.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), AppError> {
        let mut conn = self.conn()?;

        let setting = SettingRow {
            key: key.to_string(),
            value: value.to_string(),
        };

        diesel::replace_into(settings::table)
            .values(&setting)
            .execute(&mut *conn)?;

        Ok(())
    }
}
