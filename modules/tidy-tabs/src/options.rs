//! The user's settings in the form the module works with.

use meow_module_api::{Context, settings::SettingValue};

use crate::{
    activity::{DAY, HOUR},
    manifest::{
        BREAK_HOURS, CLOSE, CLOSE_DAYS, GATHER, GATHER_HOURS, KEEP_TOGETHER, NOTICE_MINUTES, SLEEP,
        SLEEP_HOURS, SLEEP_PINNED,
    },
};

/// Times are in milliseconds.
pub(crate) struct Options {
    /// None if tabs stay where they are.
    pub(crate) gather_after: Option<u64>,
    /// None if tabs stay awake.
    pub(crate) sleep_after: Option<u64>,
    pub(crate) pinned_sleep: bool,
    pub(crate) keeps_together: bool,
    /// None if tabs stay open.
    pub(crate) close_after: Option<u64>,
    /// What counts of a break before tabs close.
    pub(crate) longest_break: u64,
    /// How long the notice offers to take it back.
    pub(crate) notice_minutes: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            gather_after: Some(2 * HOUR),
            sleep_after: Some(2 * HOUR),
            pinned_sleep: false,
            keeps_together: true,
            close_after: Some(DAY),
            longest_break: 16 * HOUR,
            notice_minutes: 2,
        }
    }
}

impl Options {
    /// What Meow cannot tell is off, so that no tab goes by mistake.
    pub(crate) fn read(context: &Context) -> Self {
        let value = |key: &str| {
            let settings = context.settings();
            settings.and_then(|settings| settings.get(key)).ok()
        };
        let is_on = |key| value(key).as_ref().and_then(SettingValue::as_bool) == Some(true);
        let number = |key| {
            let number = value(key).as_ref().and_then(SettingValue::as_integer)?;
            u64::try_from(number).ok()
        };
        let time = |switch, key, unit| {
            let number = number(key).filter(|_| is_on(switch))?;
            Some(number * unit)
        };
        let notice = number(NOTICE_MINUTES).and_then(|minutes| minutes.try_into().ok());
        Self {
            gather_after: time(GATHER, GATHER_HOURS, HOUR),
            sleep_after: time(SLEEP, SLEEP_HOURS, HOUR),
            pinned_sleep: is_on(SLEEP_PINNED),
            keeps_together: is_on(KEEP_TOGETHER),
            close_after: time(CLOSE, CLOSE_DAYS, DAY),
            longest_break: number(BREAK_HOURS).unwrap_or_default() * HOUR,
            notice_minutes: notice.unwrap_or_default(),
        }
    }
}
