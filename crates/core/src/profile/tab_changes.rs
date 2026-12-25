//! Follows what the pages of the tabs do.

use meow_ui_protocol::{Tab, TabId, UiEvent};

use super::Profile;
use crate::{
    WindowId, address,
    engine::{Engine, NavigationStep, TabChange},
    tabs::OpenTab,
    website::{is_same_origin, website_name},
};

impl<E: Engine> Profile<E> {
    pub(super) fn update_tab(&mut self, id: TabId, change: impl FnOnce(&mut Tab)) {
        let Some(window) = self.window_of(id) else {
            return;
        };
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        let before = tab.clone();
        change(&mut tab.shown);
        if tab.shown.url != before.shown.url {
            tab.shown.website = website_name(&tab.shown.url);
            // The engine tells it as soon as the new website answers.
            if !is_same_origin(&tab.shown.url, &before.shown.url) {
                tab.shown.connection = None;
            }
        }
        self.show_account(id);
        self.report_update(window, &before);
    }

    /// Reports what is different from `before`.
    pub(super) fn report_update(&mut self, window: WindowId, before: &OpenTab) {
        let Some(tab) = self.tab(before.id()) else {
            return;
        };
        let (old, new) = (&before.shown, &tab.shown);
        if old == new {
            return;
        }
        // Many pages change their title all the time, for example to count messages.
        let is_worth_keeping = old.url != new.url
            || old.pinned != new.pinned
            || old.title.is_empty() != new.title.is_empty()
            || old.icon.is_none() != new.icon.is_none();
        let has_new_address = old.url != new.url;
        let tab = tab.clone();
        self.tell_modules_updated(before, &tab);
        self.emit(window, &UiEvent::TabUpdated { tab: tab.shown });
        if has_new_address {
            self.update_page_saved(window);
        }
        if is_worth_keeping {
            self.remember_tabs();
        }
    }

    /// Has to happen before the modules hear of it, which may use the tab at once.
    pub(super) fn follow(&mut self, id: TabId, step: NavigationStep) {
        if let Some(tab) = self.tab_mut(id) {
            tab.route.follow(&step);
        }
        if let NavigationStep::Committed { address, .. } = &step {
            self.note_companion(id, address);
            self.forget_failure(id);
            self.forget_program(id);
            self.follow_visit(id, Some(address));
            self.forget_popups(id);
            self.end_recording(id);
        }
        // Extensions can also load the page of a tab that sleeps.
        if matches!(step, NavigationStep::Started { .. }) {
            self.wake(id);
        }
        self.renew_search(id, &step);
        self.tell_modules_navigation(id, step);
    }

    fn is_empty(&self, id: TabId) -> bool {
        self.tab(id).is_none_or(|tab| tab.shown.url.is_empty())
    }

    pub(super) fn change_tab(&mut self, id: TabId, change: TabChange) {
        if let TabChange::Address(address) = &change
            && let Some(tab) = self.tab_mut(id)
            && tab.shown.url != *address
        {
            tab.route.leave();
        }
        let is_loaded = matches!(change, TabChange::Loading { loading: false, .. });
        let was_empty = self.is_empty(id);
        let is_icon = matches!(change, TabChange::Icon(Some(_)));
        let is_title = matches!(change, TabChange::Title(_));
        let is_address = matches!(change, TabChange::Address(_));
        let is_empty_page =
            matches!(&change, TabChange::Address(address) if self.is_empty_page(address));
        // The interface expects no title and address for an empty tab.
        self.update_tab(id, |tab| match change {
            TabChange::Title(_) if tab.url.is_empty() => tab.title.clear(),
            TabChange::Title(title) => tab.title = title,
            TabChange::Address(address) => {
                // Pages without an icon never report that. Within a site the icon mostly stays.
                if address::site(&tab.url) != address::site(&address) {
                    tab.icon = None;
                }
                tab.url = address;
                if is_empty_page {
                    tab.url.clear();
                }
            }
            TabChange::Icon(icon) => tab.icon = icon,
            TabChange::Loading {
                loading,
                can_go_back,
                can_go_forward,
            } => {
                tab.loading = loading;
                tab.can_go_back = can_go_back;
                tab.can_go_forward = can_go_forward;
            }
            TabChange::Connection(connection) => tab.connection = connection,
            TabChange::Zoom(zoom) => tab.zoom = zoom,
            TabChange::Audible(audible) => tab.media.audible = audible,
            TabChange::Muted(muted) => tab.media.muted = muted,
            TabChange::Recording { camera, microphone } => {
                tab.media.camera = camera;
                tab.media.microphone = microphone;
            }
            TabChange::Responding(responding) => tab.unresponsive = !responding,
        });
        // Until it has a page, a tab stays beside the one that opened it.
        if is_address && !(was_empty && self.is_empty(id)) {
            self.follow_website(id);
        }
        if is_address {
            self.note_visit(id);
            self.check_offer(id);
        } else if is_title || is_icon {
            self.describe_visit(id, is_title);
        }
        if is_icon {
            self.keep_bookmark_icon(id);
        }
        if is_loaded {
            self.stop_waiting_for(id);
        }
    }
}
