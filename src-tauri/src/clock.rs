//! Current Unix time. The app only needs timestamps, so no date library.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn since_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

pub fn now_secs() -> i64 {
    since_epoch().as_secs() as i64
}

pub fn now_millis() -> i64 {
    since_epoch().as_millis() as i64
}
