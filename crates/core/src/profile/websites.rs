//! What the user learns and decides about websites: their permissions, their certificate and the windows that
//! they could not open.

use std::collections::BTreeMap;

use meow_ui_protocol::{
    DecidedWebsite, Decision, Permission, PopupId, SitePermission, TabId, UiEvent, WebsiteCommand,
    WebsiteDetails, WebsiteName,
};

use super::Profile;
use crate::{
    WindowId,
    engine::{Engine, PermissionSite},
    tabs::OpenTab,
    visits::VisitAnswer,
    website::website_name,
    window::MenuTopic,
};

/// Every website shows these, whether something is decided or not.
const USUAL: [Permission; 5] = [
    Permission::Camera,
    Permission::Microphone,
    Permission::Location,
    Permission::Notifications,
    Permission::Popups,
];

impl<E: Engine> Profile<E> {
    pub(super) fn website_command(&mut self, window: WindowId, command: WebsiteCommand) {
        match command {
            WebsiteCommand::Describe => self.describe_website(window),
            WebsiteCommand::Decide {
                website,
                permission,
                decision,
            } => {
                let permission = SitePermission {
                    permission,
                    decision,
                };
                self.decide_for_website(window, &website, permission);
            }
            WebsiteCommand::OpenPopup { id } => self.open_popup(window, id),
            WebsiteCommand::List => {
                let websites = self.decided_websites();
                self.emit(window, &UiEvent::DecidedWebsites { websites });
            }
            WebsiteCommand::Reset { website } => self.reset_website(&website),
        }
    }

    fn active_tab(&self, window: WindowId) -> Option<&OpenTab> {
        let tabs = &self.window(window)?.tabs;
        tabs.get(tabs.active()?)
    }

    fn describe_website(&mut self, window: WindowId) {
        let Some(tab) = self.active_tab(window) else {
            return;
        };
        let Some(website) = tab.shown.website.clone() else {
            self.close_menu(window);
            return;
        };
        let details = WebsiteDetails {
            website,
            connection: tab.shown.connection,
            certificate: self.engine().certificate(tab.id()),
            permissions: {
                let (id, storage) = (self.id(), self.storage_of(tab.id()));
                with_usual(&self.engine().permissions(id, storage, &tab.shown.url))
            },
        };
        let details = Box::new(details);
        self.emit(window, &UiEvent::Website { details });
    }

    /// The user sees `website` while they decide.
    fn decide_for_website(
        &mut self,
        window: WindowId,
        website: &WebsiteName,
        permission: SitePermission,
    ) {
        let tab = self.active_tab(window).map(|tab| &tab.shown);
        let tab = tab.filter(|tab| tab.website.as_ref() == Some(website));
        let Some(address) = tab.map(|tab| tab.url.clone()) else {
            return;
        };
        let site = PermissionSite {
            origin: address.clone(),
            page: address,
        };
        self.engine()
            .decide_permission(self.id(), &site, permission);
        self.forget_visit_answer(site, permission.permission);
        self.describe_website(window);
        self.show_decided_websites();
    }

    fn reset_website(&mut self, website: &WebsiteName) {
        for (site, SitePermission { permission, .. }) in
            self.engine().decided_permissions(self.id())
        {
            if website_name(&site.origin).as_ref() == Some(website) {
                self.engine()
                    .forget_permissions(self.id(), &site, &[permission]);
                self.forget_visit_answer(site, permission);
            }
        }
        self.show_decided_websites();
    }

    /// Otherwise the end of the visit would change what the user decided now.
    fn forget_visit_answer(&mut self, site: PermissionSite, permission: Permission) {
        let permissions = vec![permission];
        self.questions
            .visits
            .forget(&VisitAnswer { site, permissions });
    }

    fn show_decided_websites(&self) {
        let websites = self.decided_websites();
        self.emit_to_all(&UiEvent::DecidedWebsites { websites });
    }

    /// In the order of their domains.
    fn decided_websites(&self) -> Vec<DecidedWebsite> {
        let mut websites = BTreeMap::<_, Vec<SitePermission>>::new();
        for (site, permission) in self.engine().decided_permissions(self.id()) {
            if let Some(WebsiteName { before, domain }) = website_name(&site.origin) {
                let known = websites.entry((domain, before)).or_default();
                if !known.contains(&permission) {
                    known.push(permission);
                }
            }
        }
        let websites = websites.into_iter();
        let websites = websites.map(|((domain, before), permissions)| DecidedWebsite {
            website: WebsiteName { before, domain },
            permissions,
        });
        websites.collect()
    }

    fn open_popup(&mut self, window: WindowId, id: PopupId) {
        let tab = self.active_tab(window).map(|tab| &tab.shown);
        let is_known =
            |popups: &[meow_ui_protocol::BlockedPopup]| popups.iter().any(|popup| popup.id == id);
        let Some(tab) = tab.filter(|tab| is_known(&tab.blocked_popups)) else {
            return;
        };
        let tab = tab.id;
        self.close_menu(window);
        self.update_tab(tab, |tab| tab.blocked_popups.retain(|popup| popup.id != id));
        self.engine().open_blocked_popup(tab, id);
    }

    /// Another page took the place of the one that wanted to open them.
    pub(super) fn forget_popups(&mut self, id: TabId) {
        self.update_tab(id, |tab| tab.blocked_popups.clear());
        let window = self.window_of(id).and_then(|window| self.window(window));
        if let Some(window) = window
            && window.tabs.active() == Some(id)
            && matches!(window.menu, Some(MenuTopic::Popups))
        {
            self.close_menu(window.id);
        }
    }
}

/// Puts the usual permissions first.
fn with_usual(decided: &[SitePermission]) -> Vec<SitePermission> {
    let usual = USUAL.map(|permission| {
        let known = decided.iter().find(|known| known.permission == permission);
        known.copied().unwrap_or(SitePermission {
            permission,
            decision: match permission {
                Permission::Popups => Decision::Blocked,
                _ => Decision::Ask,
            },
        })
    });
    let others = decided.iter();
    let others = others.filter(|known| !USUAL.contains(&known.permission));
    usual.iter().chain(others).copied().collect()
}
