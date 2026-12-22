//! The time of day. Everything that needs it gets a [`Clock`], so that tests decide what time it is.

use std::time::{SystemTime, UNIX_EPOCH};

use meow_module_api::tabs::Timestamp;

/// Tells the current time.
pub type Clock = fn() -> Timestamp;

/// The clock of the computer.
pub fn system_time() -> Timestamp {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    Timestamp(since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    }))
}
