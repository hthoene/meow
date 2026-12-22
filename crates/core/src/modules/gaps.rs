//! What modules ask for and this Meow does not offer.

use meow_module_api::{Error, EventKind, Manifest};
use tracing::warn;

/// The events that the browser sends to modules which ask for them.
const SENT_EVENTS: [EventKind; 9] = [
    EventKind::TabCreated,
    EventKind::TabUpdated,
    EventKind::TabActivated,
    EventKind::TabClosed,
    EventKind::NavigationStarted,
    EventKind::NavigationCommitted,
    EventKind::NavigationFinished,
    EventKind::NavigationFailed,
    EventKind::ThemeChanged,
];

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
        ("a menu entry", shown.menus.is_empty()),
        (
            "a panel of a toolbar button",
            shown.toolbar.iter().all(|button| button.panel.is_none()),
        ),
        ("an own page", shown.pages.is_empty()),
        ("a panel", shown.panels.is_empty()),
        ("a source of suggestions", !shown.suggestions),
    ];
    for (part, _) in parts.iter().filter(|(_, is_unused)| !is_unused) {
        warn!(module, "{}", Error::unsupported(part));
    }
}
