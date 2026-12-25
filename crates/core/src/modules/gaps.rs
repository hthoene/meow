//! What this Meow offers to modules, and what they ask for in vain.

use meow_module_api::{ApiVersion, Error, EventKind, Manifest, feature, host::HostInfo};
use meow_ui_protocol::Platform;
use tracing::warn;

use super::{menus::is_in_page, surfaces::can_open};
use crate::{Environment, settings::Settings};

/// The events that the browser sends to modules which ask for them.
const SENT_EVENTS: [EventKind; 12] = [
    EventKind::TabCreated,
    EventKind::TabUpdated,
    EventKind::TabActivated,
    EventKind::TabClosed,
    EventKind::NavigationStarted,
    EventKind::NavigationCommitted,
    EventKind::NavigationFinished,
    EventKind::NavigationFailed,
    EventKind::ThemeChanged,
    EventKind::UserActive,
    EventKind::DownloadCreated,
    EventKind::DownloadUpdated,
];

pub(super) fn describe_host(environment: &Environment, settings: &Settings) -> HostInfo {
    let platform = match environment.platform {
        Platform::Windows => meow_module_api::host::Platform::Windows,
        Platform::Linux => meow_module_api::host::Platform::Linux,
        Platform::MacOs => meow_module_api::host::Platform::MacOs,
    };
    let language = settings.appearance.language.as_ref();
    let features = [
        feature::NAVIGATION_GUARD,
        feature::REQUEST_FILTER,
        feature::NETWORK_RULES,
        feature::DOCUMENT_HOOK,
        feature::DOCUMENT_VIEWER,
        feature::STORAGE_DIRECTORY,
    ];
    HostInfo::new(ApiVersion::CURRENT, environment.version, platform)
        .locale(language.unwrap_or(&environment.language).as_str())
        .features(features.map(str::to_owned))
}

/// Tells the author of a module what this Meow does not do with it. Calls fail with an error, but
/// declarations would just have no effect.
pub(super) fn report_gaps(manifest: &Manifest) {
    let module = &manifest.id;
    let events = manifest.events.iter();
    for event in events.filter(|event| !SENT_EVENTS.contains(event)) {
        warn!(
            module,
            "{}",
            Error::unsupported(&format!("event `{event}`"))
        );
    }
    let shown = &manifest.contributes;
    let parts = [
        (
            "an entry in the main menu or in the menu of a tab",
            shown.menus.iter().all(|entry| is_in_page(entry.location)),
        ),
        (
            "a panel that is no popup",
            shown.panels.iter().all(can_open),
        ),
        ("a source of suggestions", !shown.suggestions),
    ];
    for (part, _) in parts.iter().filter(|(_, is_unused)| !is_unused) {
        warn!(module, "{}", Error::unsupported(part));
    }
}
