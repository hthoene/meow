//! The user's settings in the form the module works with.

use meow_module_api::{Context, settings::SettingValue};

use crate::{
    activity::{DAY, HOUR, SHORT_BREAK},
    manifest::{
        BREAK_HOURS, CLOSE, CLOSE_AFTER, KEEP_TOGETHER, NOTICE_MINUTES, SLEEP, SLEEP_HOURS,
        SLEEP_PINNED,
    },
};

/// Times are in milliseconds.
pub(crate) struct Options {
    /// None if tabs stay awake.
    pub(crate) sleep_after: Option<u64>,
    pub(crate) pinned_sleep: bool,
    pub(crate) keeps_together: bool,
    /// None if tabs stay open.
    pub(crate) close_after: Option<u64>,
    /// What counts of a break before tabs close. A break alone never makes a tab old enough.
    pub(crate) longest_break: u64,
    /// How long the notice offers to take it back.
    pub(crate) notice_minutes: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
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
        let sleep_after = number(SLEEP_HOURS).map(|hours| hours * HOUR);
        let close_after = value(CLOSE_AFTER)
            .as_ref()
            .and_then(SettingValue::as_time_span);
        let close_after = close_after.and_then(|time| time.duration().as_millis().try_into().ok());
        let close_after = close_after.filter(|_| is_on(CLOSE));
        let notice = number(NOTICE_MINUTES).and_then(|minutes| minutes.try_into().ok());
        Self {
            sleep_after: sleep_after.filter(|_| is_on(SLEEP)),
            pinned_sleep: is_on(SLEEP_PINNED),
            keeps_together: is_on(KEEP_TOGETHER),
            close_after,
            longest_break: if close_after.is_some_and(|time| time < DAY) {
                SHORT_BREAK
            } else {
                number(BREAK_HOURS).unwrap_or_default() * HOUR
            },
            notice_minutes: notice.unwrap_or_default(),
        }
    }
    /// How often to look for tabs to close, so that short times are kept about right.
    pub(crate) fn closing_step(&self) -> u64 {
        self.close_after.map_or(u64::MAX, |time| time / 4)
    }
}
