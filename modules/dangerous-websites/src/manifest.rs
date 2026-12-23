//! What Meow shows of the module: its settings.

use meow_module_api::{
    ApiVersion, Manifest, Permission, StartMode, UrlPattern,
    contribute::{Contributions, Setting},
    feature,
    settings::{SettingKind, SettingOption},
};

use crate::german::german;

pub(crate) const ENABLED: &str = "enabled";
pub(crate) const ALLOWED_SITES: &str = "allowed-sites";
pub(crate) const CONTINUE_FOR: &str = "continue-for";
pub(crate) const HAGEZI: &str = "list-hagezi";
pub(crate) const DESTROYLIST: &str = "list-destroylist";
pub(crate) const PHISHING_ARMY: &str = "list-phishing-army";
pub(crate) const UPDATE_HOURS: &str = "update-hours";
pub(crate) const CUSTOM_LISTS: &str = "custom-lists";

/// Values of [`CONTINUE_FOR`].
pub(crate) const TEN_MINUTES: &str = "ten-minutes";
pub(crate) const ONE_HOUR: &str = "one-hour";
const UNTIL_MEOW_CLOSES: &str = "session";

/// Values of [`HAGEZI`].
pub(crate) const OFF: &str = "off";
pub(crate) const MEDIUM: &str = "medium";
const FULL: &str = "full";

/// Phishing websites often exist for less than a day.
pub(crate) const DEFAULT_UPDATE_HOURS: u64 = 4;

const LISTS: &str = "Lists";

pub(crate) fn manifest() -> Manifest {
    Manifest::new(
        "dangerous-websites",
        "Dangerous websites",
        env!("CARGO_PKG_VERSION"),
        ApiVersion::new(1, 0),
    )
    .description("Warns you before a website opens that is known for phishing, malware or fraud.")
    .permissions([Permission::Network, Permission::Fetch])
    .sites([UrlPattern::all()])
    .requires([feature::NAVIGATION_GUARD.to_owned()])
    .start(StartMode::BeforePages)
    .private_windows(true)
    .contributes(Contributions::new().settings(settings()))
    .translations([german()])
}

fn settings() -> Vec<Setting> {
    let hours = SettingKind::Integer {
        default: DEFAULT_UPDATE_HOURS.cast_signed(),
        min: 1,
        max: 720,
    };
    vec![
        toggle(ENABLED, "Warn about dangerous websites")
            .description("Meow compares each page with the lists on this computer. Nobody learns what you visit."),
        list(ALLOWED_SITES, "Exceptions").description(
            "No warning appears for these websites and their subdomains, for example example.com.",
        ),
        choice(
            CONTINUE_FOR,
            "“Continue anyway” applies",
            UNTIL_MEOW_CLOSES,
            &[
                (TEN_MINUTES, "10 minutes"),
                (ONE_HOUR, "1 hour"),
                (UNTIL_MEOW_CLOSES, "Until Meow closes"),
            ],
        )
        .description("Only for the website you were warned about."),
        choice(
            HAGEZI,
            "HaGeZi Threat Intelligence",
            FULL,
            &[(OFF, "Off"), (MEDIUM, "Medium"), (FULL, "Full")],
        )
        .description(
            "Phishing, malware and fraud. The medium list is a third as large and finds much less.",
        )
        .section(LISTS),
        toggle(DESTROYLIST, "Destroylist")
            .description("Phishing on services where everybody can create a website, such as pages.dev or weebly.com.")
            .section(LISTS),
        Setting::new(PHISHING_ARMY, "Phishing Army", SettingKind::Toggle { default: false })
            .description("Finds some more phishing. Some of its sources only allow personal use.")
            .section(LISTS),
        list(CUSTOM_LISTS, "Own lists")
            .description(
                "Addresses of further lists with one domain per line, starting with https://.",
            )
            .section(LISTS),
        Setting::new(UPDATE_HOURS, "Update interval in hours", hours)
            .description("New phishing websites appear all the time, so short intervals protect better.")
            .section(LISTS),
    ]
}

fn toggle(key: &str, title: &str) -> Setting {
    Setting::new(key, title, SettingKind::Toggle { default: true })
}

fn list(key: &str, title: &str) -> Setting {
    let default = Vec::new();
    Setting::new(key, title, SettingKind::List { default })
}

fn choice(key: &str, title: &str, default: &str, options: &[(&str, &str)]) -> Setting {
    let options = options.iter();
    let kind = SettingKind::Choice {
        default: default.to_owned(),
        options: options
            .map(|(value, title)| SettingOption::new(*value, *title))
            .collect(),
    };
    Setting::new(key, title, kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_is_valid_and_complete_in_german() {
        let manifest = manifest();

        assert_eq!(manifest.validate(), Ok(()));
        assert_eq!(manifest.untranslated("de"), Vec::<String>::new());
        assert_eq!(manifest.localized("de-DE").name, "Gefährliche Websites");
    }
}
