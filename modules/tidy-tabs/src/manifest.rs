//! What Meow shows of the module: its settings.

use meow_module_api::{
    ApiVersion, EventKind, Manifest, Permission,
    contribute::{Contributions, Setting, SettingsArea},
    settings::SettingKind,
};

use crate::german::german;

pub(crate) const GATHER: &str = "gather";
pub(crate) const GATHER_HOURS: &str = "gather-hours";
pub(crate) const SLEEP: &str = "sleep";
pub(crate) const SLEEP_HOURS: &str = "sleep-hours";
pub(crate) const SLEEP_PINNED: &str = "sleep-pinned";
pub(crate) const KEEP_TOGETHER: &str = "keep-together";
pub(crate) const CLOSE: &str = "close";
pub(crate) const CLOSE_DAYS: &str = "close-days";
pub(crate) const BREAK_HOURS: &str = "break-hours";
pub(crate) const NOTICE_MINUTES: &str = "notice-minutes";

const SHORT_BREAKS: &str = "Of a break without Meow, only half an hour counts.";

pub(crate) fn manifest() -> Manifest {
    Manifest::new(
        "tidy-tabs",
        "Tidying up",
        env!("CARGO_PKG_VERSION"),
        ApiVersion::new(1, 0),
    )
    .description("Tabs that you no longer use move together, fall asleep and close after a while.")
    .permissions([Permission::Tabs])
    .events([EventKind::TabActivated, EventKind::UserActive])
    .contributes(
        Contributions::new()
            .settings(settings())
            .settings_area(SettingsArea::Tabs),
    )
    .translations([german()])
}

fn settings() -> Vec<Setting> {
    vec![
        toggle(GATHER, "Gather unused tabs").description(
            "Tabs of the same website share one entry in the tab bar. A click on it lists them.",
        ),
        number(GATHER_HOURS, "Gather after hours without use", 2, 1, 72)
            .needs(GATHER.to_owned())
            .description(SHORT_BREAKS),
        toggle(SLEEP, "Put unused tabs to sleep").description(
            "A sleeping tab keeps its place and frees its memory. The page loads again when you look at it. Tabs with sound, a recording, a download or input stay awake.",
        ),
        number(SLEEP_HOURS, "Sleep after hours without use", 2, 1, 72)
            .needs(SLEEP.to_owned())
            .description(SHORT_BREAKS),
        Setting::new(
            SLEEP_PINNED,
            "Let pinned tabs sleep too",
            SettingKind::Toggle { default: false },
        )
        .needs(SLEEP.to_owned())
        .description(
            "Pinned mail and chat pages send no notifications while they sleep.",
        ),
        toggle(KEEP_TOGETHER, "Keep tabs together that you switch between").description(
            "If you go back and forth twice within ten minutes, using one tab also keeps the other for three days.",
        ),
        toggle(CLOSE, "Close unused tabs").description(
            "Tabs stay open if they are visible or pinned, play sound, use the camera, microphone or screen, download something or contain input.",
        ),
        number(CLOSE_DAYS, "Close after days without use", 1, 1, 60).needs(CLOSE.to_owned()),
        number(BREAK_HOURS, "Longest break that counts, in hours", 16, 1, 72)
            .needs(CLOSE.to_owned())
            .description(
                "A longer break without Meow counts no more than this, so tabs from Friday evening are still there on Monday morning.",
            ),
        number(NOTICE_MINUTES, "Offer “Undo” for minutes", 2, 0, 60)
            .needs(CLOSE.to_owned())
            .description(
                "Appears in the toolbar after tabs were closed, 0 for never. They also stay in “Recently closed”.",
            ),
    ]
}

fn toggle(key: &str, title: &str) -> Setting {
    Setting::new(key, title, SettingKind::Toggle { default: true })
}

fn number(key: &str, title: &str, default: i64, min: i64, max: i64) -> Setting {
    Setting::new(key, title, SettingKind::Integer { default, min, max })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_is_valid_and_complete_in_german() {
        let manifest = manifest();
        assert_eq!(manifest.validate(), Ok(()));
        assert_eq!(manifest.untranslated("de"), Vec::<String>::new());
    }
}
