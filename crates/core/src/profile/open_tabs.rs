//! Shows an open tab instead of opening the same address again.

use std::cmp::Reverse;

use meow_ui_protocol::{AccountId, HttpsMode, TabId};

use super::Profile;
use crate::{
    WindowId,
    engine::{Engine, NewTab},
    route::Wanted,
    tabs::Place,
    website::website,
};

impl<E: Engine> Profile<E> {
    /// Whether the engine tries HTTPS first and knows a way on for websites without it.
    pub(super) fn upgrades(&self) -> bool {
        self.data.settings.get().privacy.https != HttpsMode::Off
    }

    /// None if a new tab has to open, because no other one could show the address or the user does
    /// not want that.
    pub(super) fn wanted(&self, address: &str) -> Option<Wanted> {
        let avoids = self.data.settings.get().tabs.avoid_duplicates;
        avoids.then(|| Wanted::new(address, self.upgrades()))?
    }

    /// The tab with this address that was used last, apart from `except`. Another account shows something else
    /// there.
    pub(super) fn find_open(
        &self,
        wanted: &Wanted,
        account: Option<AccountId>,
        except: Option<TabId>,
    ) -> Option<TabId> {
        let staying = self
            .browser_windows()
            .filter(|window| window.closing.is_none());
        let tabs = staying.flat_map(|window| {
            let active = window.tabs.active();
            let tabs = window.tabs.all().iter();
            tabs.map(move |tab| (active == Some(tab.id()), tab))
        });
        let mut found: Vec<_> = tabs
            .filter(|(_, tab)| Some(tab.id()) != except && tab.account == account)
            .filter(|(_, tab)| tab.route.leads_to(wanted, &tab.shown.url))
            .collect();
        // Of equal ones, the first belongs to the window that was used last.
        found.sort_by_key(|(is_active, tab)| Reverse((*is_active, tab.last_used())));
        found.first().map(|(_, tab)| tab.id())
    }

    /// Shows a tab, in front of the other windows if it is in another one than `current`.
    fn show_open(&mut self, tab: TabId, current: Option<WindowId>) {
        let Some(id) = self.window_of(tab) else {
            return;
        };
        let is_shown = self.window(id).is_some_and(|window| window.shown);
        if is_shown && current != Some(id) {
            self.engine().focus_window(id);
        }
        self.activate(tab);
    }

    /// Opens addresses from another program in the last window, or only brings it to the front.
    pub(super) fn launch_addresses(&mut self, addresses: Vec<String>) {
        let Some(window) = self.browser_windows().next() else {
            return self.open_window(addresses);
        };
        let (window, is_shown) = (window.id, window.shown);
        if addresses.is_empty() && is_shown {
            self.engine().focus_window(window);
        }
        for address in addresses {
            let wanted = self.wanted(&address);
            let open = wanted
                .as_ref()
                .and_then(|wanted| self.find_open(wanted, None, None));
            if let Some(open) = open {
                let is_local = wanted.is_some_and(|wanted| wanted.is_local());
                let reloads = is_local && self.data.settings.get().tabs.reload_local;
                if reloads && self.is_asleep(open) {
                    // Showing it could bring back the page as it was.
                    self.load(open);
                    self.show_open(open, None);
                } else {
                    self.show_open(open, None);
                    if reloads {
                        self.reload_local(open);
                    }
                }
            } else {
                if is_shown {
                    self.engine().focus_window(window);
                }
                self.open_tab(window, &address, Place::End, true);
            }
        }
    }

    /// Someone who opens a page of their own computer again mostly changed it.
    fn reload_local(&mut self, tab: TabId) {
        let is_loading = self.tab(tab).is_none_or(|tab| tab.shown.loading);
        if !is_loading {
            self.engine().reload_unless_edited(tab);
        }
    }

    /// Shows an address that the user entered, in the open tab if another one shows it already.
    pub(super) fn enter(&mut self, tab: TabId, address: &str) {
        self.enter_known_as(tab, address, None);
    }

    /// Shows an address that the user typed, which counts for its website from then on. A tab that `other`
    /// leads to shows it as well.
    pub(super) fn enter_typed(&mut self, tab: TabId, address: &str, other: Option<&str>) {
        if self.enter_known_as(tab, address, other)
            && let Some(tab) = self.tab_mut(tab)
        {
            tab.route.expect_typed();
        }
    }

    /// Returns false if another tab shows it already.
    fn enter_known_as(&mut self, tab: TabId, address: &str, other: Option<&str>) -> bool {
        let mut names = [Some(address), other].into_iter().flatten();
        let open = names.find_map(|name| {
            let wanted = self.wanted(name).filter(|_| self.is_unused(tab))?;
            let account = self.account_for(Some(tab), name);
            self.find_open(&wanted, account, Some(tab))
        });
        if let Some(open) = open {
            self.switch_to(tab, open);
        } else {
            self.navigate(tab, address);
        }
        open.is_none()
    }

    /// Shows another tab instead of `tab`, which goes if the user has not used it.
    pub(super) fn switch_to(&mut self, tab: TabId, open: TabId) {
        let was_unused = self.is_unused(tab);
        self.show_open(open, self.window_of(tab));
        if was_unused {
            self.close_tab(tab);
        }
    }

    /// Whether a tab still shows what new ones show.
    fn is_unused(&self, tab: TabId) -> bool {
        let start = &self.data.settings.get().new_tab_address;
        let start = Wanted::new(start, self.upgrades());
        self.tab(tab).is_some_and(|tab| {
            let url = &tab.shown.url;
            url.is_empty() || start.is_some_and(|start| tab.route.leads_to(&start, url))
        })
    }

    /// A page opened a tab. It goes again if a link leads to a page that is already open.
    pub(super) fn add_opened(&mut self, opener: TabId, new: &NewTab) {
        let (window, own) = (new.window, self.window_of(opener));
        let link = new.link.as_deref();
        let used = self.tab(opener).and_then(|tab| tab.account);
        let page = self.tab(opener).map(|tab| tab.shown.url.clone());
        let leaves = link.is_some_and(|link| {
            self.leaves_account(opener, page.as_deref().unwrap_or_default(), link)
        });
        let account = used.filter(|_| !leaves);
        let wanted = link.and_then(|link| self.wanted(link));
        // A link to the page itself asks for a second one.
        let open = wanted.and_then(|wanted| self.find_open(&wanted, account, Some(opener)));
        if let Some(open) = open {
            self.engine().close_tab(new.id);
            self.show_open(open, own);
        } else if let Some(link) = link.filter(|_| leaves) {
            self.engine().close_tab(new.id);
            self.open_tab(window, link, Place::After(opener), new.foreground);
        } else {
            let mut tab = self.describe_new_tab(new.id, "");
            tab.account = account;
            tab.website = match &new.link {
                Some(link) => website(link),
                None => self.tab(opener).and_then(|opener| opener.website.clone()),
            };
            self.add(window, tab, Place::After(opener), new.foreground);
            let is_shown = self.window(window).is_some_and(|window| window.shown);
            if is_shown && new.foreground && own != Some(window) {
                self.engine().focus_window(window);
            }
        }
    }
}
