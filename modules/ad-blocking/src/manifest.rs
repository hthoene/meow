//! What Meow shows of the module: settings and commands.

use meow_module_api::{
    ApiVersion, EventKind, Manifest, Permission, StartMode, UrlPattern,
    contribute::{Command, Contributions, Setting, ToolbarButton},
    feature,
    settings::SettingKind,
};

use crate::{catalog::LISTS, german::german};

pub(crate) const ENABLED: &str = "enabled";
pub(crate) const BLOCK_ADS: &str = "block-ads";
pub(crate) const BLOCK_TRACKERS: &str = "block-trackers";
pub(crate) const HIDE_ELEMENTS: &str = "hide-elements";
pub(crate) const PAGE_SCRIPTS: &str = "page-scripts";
pub(crate) const ALLOWED_SITES: &str = "allowed-sites";
pub(crate) const UPDATE_HOURS: &str = "update-hours";
pub(crate) const CUSTOM_LISTS: &str = "custom-lists";
pub(crate) const CUSTOM_RULES: &str = "custom-rules";

pub(crate) const TOGGLE_SITE: &str = "toggle-site";
pub(crate) const UPDATE_LISTS: &str = "update-lists";

const FILTER_LISTS: &str = "Filter lists";

pub(crate) fn manifest() -> Manifest {
    let settings = general_settings()
        .into_iter()
        .chain(LISTS.iter().map(|list| {
            toggle(list.key, list.title, list.description, list.enabled).section(FILTER_LISTS)
        }))
        .chain(list_settings());
    let commands = [
        Command::new(TOGGLE_SITE, "Block or allow ads on the current website")
            .icon("shield".to_owned()),
        Command::new(UPDATE_LISTS, "Update filter lists now"),
    ];
    Manifest::new(
        "ad-blocking",
        "Ad and tracker blocking",
        env!("CARGO_PKG_VERSION"),
        ApiVersion::new(1, 0),
    )
    .description("Blocks advertising and trackers on websites.")
    .permissions([
        Permission::Network,
        Permission::Pages,
        Permission::Fetch,
        Permission::Tabs,
    ])
    .events([EventKind::NavigationCommitted])
    .sites([UrlPattern::all()])
    .requires([feature::REQUEST_FILTER, feature::DOCUMENT_HOOK].map(str::to_owned))
    .start(StartMode::BeforePages)
    .private_windows(true)
    .contributes(
        Contributions::new()
            .commands(commands)
            .toolbar([ToolbarButton::new(TOGGLE_SITE)])
            .settings(settings.collect::<Vec<_>>()),
    )
    .translations([german()])
}

fn toggle(key: &str, title: &str, description: &str, default: bool) -> Setting {
    Setting::new(key, title, SettingKind::Toggle { default }).description(description)
}

fn list(key: &str, title: &str, description: &str) -> Setting {
    let kind = SettingKind::List {
        default: Vec::new(),
    };
    Setting::new(key, title, kind).description(description)
}

fn general_settings() -> [Setting; 6] {
    [
        toggle(
            ENABLED,
            "Block ads and trackers",
            "Turns the whole protection on or off.",
            true,
        ),
        toggle(
            BLOCK_ADS,
            "Block ads",
            "Uses the filter lists against advertising.",
            true,
        ),
        toggle(
            BLOCK_TRACKERS,
            "Block trackers",
            "Uses the filter lists against services that follow you across websites.",
            true,
        ),
        toggle(
            HIDE_ELEMENTS,
            "Hide leftover elements",
            "Removes empty spaces and ads that are part of the page itself.",
            true,
        ),
        toggle(
            PAGE_SCRIPTS,
            "Use page scripts",
            "Needed against ads in videos and against websites that refuse ad blockers.",
            true,
        ),
        list(
            ALLOWED_SITES,
            "Allowed websites",
            "Nothing is blocked on these websites and their subdomains, for example example.com.",
        ),
    ]
}

fn list_settings() -> [Setting; 3] {
    let hours = SettingKind::Integer {
        default: 24,
        min: 1,
        max: 720,
    };
    [
        Setting::new(UPDATE_HOURS, "Update interval in hours", hours)
            .description("How often Meow looks for new versions of the filter lists.")
            .section(FILTER_LISTS),
        list(
            CUSTOM_LISTS,
            "Own filter lists",
            "Addresses of further filter lists, starting with https://.",
        )
        .section(FILTER_LISTS),
        list(
            CUSTOM_RULES,
            "Own rules",
            "Rules in the syntax of Adblock Plus, for example ||ads.example.com^.",
        )
        .section(FILTER_LISTS),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button;

    #[test]
    fn the_manifest_is_valid_and_complete_in_german() {
        let manifest = manifest();

        assert_eq!(manifest.validate(), Ok(()));
        assert_eq!(manifest.untranslated("de"), Vec::<String>::new());
        for title in [button::BLOCKED, button::ALLOWED] {
            assert_ne!(manifest.translate("de", title), title);
        }
        assert_eq!(
            manifest.localized("de-DE").name,
            "Werbe- und Trackerblocker"
        );
    }

    #[test]
    fn every_setting_has_a_description() {
        let settings = manifest().contributes.settings;

        assert!(
            settings
                .iter()
                .all(|setting| !setting.description.is_empty())
        );
    }
}
