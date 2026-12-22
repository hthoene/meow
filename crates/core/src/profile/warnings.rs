//! Warnings that take the place of a dangerous page.

use meow_module_api::navigation::{self as api, Threat, Visit};
use meow_ui_protocol::{self as ui, PageAddress, TabId, UiEvent, WarningId};

use super::Profile;
use crate::{WindowId, engine::Engine, website::host_of};

/// The number of the warning follows. The address of the website stays out of it, because the history of
/// the tab keeps it.
const WARNING_PAGE: &str = "meow://warning/?";
const SECONDS_PER_MINUTE: u64 = 60;

/// The warnings of all open tabs. They stay after the user went on, since the way back can lead to them.
#[derive(Default)]
pub(super) struct Warnings {
    known: Vec<KnownWarning>,
    last_id: u32,
}

struct KnownWarning {
    id: WarningId,
    tab: TabId,
    address: String,
    /// The page that the tab showed before.
    previous: String,
    warning: api::Warning,
}

impl Warnings {
    fn add(&mut self, describe: impl FnOnce(WarningId) -> KnownWarning) -> WarningId {
        self.last_id += 1;
        let id = WarningId(self.last_id);
        self.known.push(describe(id));
        id
    }

    fn get(&self, id: WarningId) -> Option<&KnownWarning> {
        self.known.iter().find(|known| known.id == id)
    }

    /// The website behind the address of a warning.
    pub(super) fn website(&self, page: &str) -> Option<&str> {
        let id = page.strip_prefix(WARNING_PAGE)?.parse().ok()?;
        self.get(WarningId(id)).map(|known| known.address.as_str())
    }

    /// The tab is gone.
    pub(super) fn forget(&mut self, tab: TabId) {
        self.known.retain(|known| known.tab != tab);
    }
}

impl KnownWarning {
    fn describe(&self) -> ui::Warning {
        let api::Warning {
            site,
            threat,
            source,
            continue_for,
            ..
        } = &self.warning;
        let minutes = continue_for.map(|duration| duration.as_secs().div_ceil(SECONDS_PER_MINUTE));
        ui::Warning {
            id: self.id,
            site: site.clone(),
            threat: match threat {
                Threat::Phishing => ui::Threat::Phishing,
                Threat::Malware => ui::Threat::Malware,
                _ => ui::Threat::Harmful,
            },
            source: source.clone(),
            continue_minutes: minutes.map(|minutes| u32::try_from(minutes).unwrap_or(u32::MAX)),
        }
    }
}

impl<E: Engine> Profile<E> {
    /// Shows a warning instead of the page that wanted to open.
    pub(super) fn warn(&mut self, tab: TabId, address: String, warning: api::Warning) {
        let previous = self.tab(tab).map_or_default(|tab| tab.shown.url.clone());
        let id = self.warnings.add(|id| KnownWarning {
            id,
            tab,
            address,
            previous,
            warning,
        });
        let page = format!("{WARNING_PAGE}{}", id.0);
        self.engine().navigate(tab, &page);
    }

    pub(super) fn describe_warning(&self, window: WindowId, id: WarningId) {
        if let Some(known) = self.warnings.get(id) {
            let warning = known.describe();
            self.emit(window, &UiEvent::Warning { warning });
        }
    }

    /// Leads back to the previous page, or away from the tab if there is none. The previous page can be
    /// dangerous as well, for example after a reload, and would only lead to the next warning.
    pub(super) fn leave_warning(&mut self, id: WarningId) {
        let Some(known) = self.warnings.get(id) else {
            return;
        };
        let tab = known.tab;
        let previous = Visit::new(&known.previous, host_of(&known.previous));
        let is_safe = self.data.modules.hooks().on_navigation(&previous).is_none();
        let window = self.window_of(tab).and_then(|window| self.window(window));
        let Some(window) = window else { return };
        if is_safe
            && window
                .tabs
                .get(tab)
                .is_some_and(|tab| tab.shown.can_go_back)
        {
            self.engine().go_back(tab);
        } else if window.tabs.all().len() > 1 {
            self.close_tab(tab);
        } else {
            let address = &self.data.settings.get().new_tab_address;
            self.engine().navigate(tab, address);
        }
    }

    /// Opens the website after all. The page of the warning does the rest, so that the website takes its
    /// place in the history.
    pub(super) fn ignore_warning(&self, window: WindowId, id: WarningId) {
        let Some(known) = self.warnings.get(id) else {
            return;
        };
        let api::Warning {
            site, continue_for, ..
        } = &known.warning;
        let hooks = self.data.modules.hooks();
        hooks.continue_to(site.clone(), *continue_for);
        let address = PageAddress(known.address.clone());
        self.emit(window, &UiEvent::WarningIgnored { id, address });
    }
}
