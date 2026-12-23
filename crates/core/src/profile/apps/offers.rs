//! Finds out which of the open websites can be installed. That costs a page nothing, because it starts once
//! the page is there, and most have no manifest.

use std::{
    collections::{HashMap, VecDeque},
    rc::Rc,
};

use meow_module_api::network::{FetchId, FetchRequest, FetchResult};
use meow_ui_protocol::{AppOffer, TabId};

use crate::{
    Kept,
    apps::{Offer, manifest_address, read_manifest},
    engine::Engine,
    profile::Profile,
    website::is_same_origin,
};

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
/// Enough for going back and forth between websites.
const MAX_KNOWN: usize = 32;

#[derive(Default)]
pub(in crate::profile) struct Offers {
    /// What the pages of these tabs offer, whether it is installed or not.
    tabs: HashMap<TabId, Rc<Offer>>,
    requests: Vec<Request>,
    /// By the address of the manifest. None for websites that offer nothing.
    known: VecDeque<(String, Option<Rc<Offer>>)>,
}

struct Request {
    id: FetchId,
    tab: TabId,
    page: String,
    manifest: String,
}

impl Offers {
    pub(super) fn get(&self, tab: TabId) -> Option<Rc<Offer>> {
        self.tabs.get(&tab).cloned()
    }

    pub(in crate::profile) fn forget(&mut self, tab: TabId) {
        self.tabs.remove(&tab);
        self.requests.retain(|request| request.tab != tab);
    }
}

impl Offer {
    pub(super) fn describe(&self, icon: Option<String>) -> AppOffer {
        AppOffer {
            name: self.name.clone(),
            website: self.website.clone(),
            icon,
        }
    }

    pub(super) fn host(&self) -> String {
        format!("{}{}", self.website.before, self.website.domain)
    }
}

impl<E: Engine> Profile<E> {
    /// The page of a tab has loaded and names a manifest.
    pub(in crate::profile) fn find_offer(&mut self, tab: TabId, page: &str, manifest: &str) {
        let is_app = self.window_of(tab).is_none_or(|id| self.is_app_window(id));
        // Private windows cannot install anything.
        if is_app || self.is_temporary() || !self.shows(tab, page) {
            return;
        }
        let Some(manifest) = manifest_address(page, manifest) else {
            return;
        };
        let known = self.apps.offers.known.iter();
        let mut known = known.filter(|(address, _)| *address == manifest);
        if let Some((_, offer)) = known.next() {
            let offer = offer.clone();
            self.set_offer(tab, offer);
            return;
        }
        let requests = &self.apps.offers.requests;
        if requests
            .iter()
            .any(|known| known.tab == tab && known.manifest == manifest)
        {
            return;
        }
        let id = self.next_request();
        let request = FetchRequest::new(&manifest).max_size(Some(MAX_MANIFEST_BYTES));
        // No website may pass it on to another one.
        let sites = Vec::new().into();
        self.apps.offers.requests.push(Request {
            id,
            tab,
            page: page.to_owned(),
            manifest,
        });
        self.engine()
            .fetch(self.id(), id, request, sites, Kept::default());
    }

    /// Whether the tab still shows this website.
    fn shows(&self, tab: TabId, page: &str) -> bool {
        self.tab(tab)
            .is_some_and(|tab| is_same_origin(&tab.shown.url, page))
    }

    /// Returns the result if it is something else.
    pub(in crate::profile) fn receive_manifest(
        &mut self,
        result: FetchResult,
    ) -> Option<FetchResult> {
        let requests = &mut self.apps.offers.requests;
        let Some(position) = requests.iter().position(|request| request.id == result.id) else {
            return Some(result);
        };
        let Request {
            tab,
            page,
            manifest,
            ..
        } = requests.remove(position);
        let response = result.outcome.ok()?;
        let content = (response.status == 200).then_some(response.body);
        let offer = content.and_then(|content| read_manifest(&content, &manifest, &page));
        let offer = offer.map(Rc::new);
        let known = &mut self.apps.offers.known;
        known.push_back((manifest, offer.clone()));
        if known.len() > MAX_KNOWN {
            known.pop_front();
        }
        if self.shows(tab, &page) {
            self.set_offer(tab, offer);
        }
        None
    }

    fn set_offer(&mut self, tab: TabId, offer: Option<Rc<Offer>>) {
        // The manifest can belong to a page of another website that shares it.
        let offer = offer.filter(|offer| self.shows(tab, &offer.address));
        match offer {
            Some(offer) => drop(self.apps.offers.tabs.insert(tab, offer)),
            None => drop(self.apps.offers.tabs.remove(&tab)),
        }
        self.show_offer(tab);
    }

    fn show_offer(&mut self, tab: TabId) {
        let offer = self.apps.offers.tabs.get(&tab);
        let is_new = offer.is_some_and(|offer| !self.apps.installed.is_installed(offer));
        self.update_tab(tab, |tab| tab.installable = is_new);
    }

    /// An app is there or gone, which changes what other tabs offer.
    pub(super) fn renew_offers(&mut self) {
        let tabs: Vec<_> = self.apps.offers.tabs.keys().copied().collect();
        for tab in tabs {
            self.show_offer(tab);
        }
    }

    /// The tab has another address now.
    pub(in crate::profile) fn check_offer(&mut self, tab: TabId) {
        let offer = self.apps.offers.get(tab);
        if offer.is_some_and(|offer| !self.shows(tab, &offer.address)) {
            self.set_offer(tab, None);
        }
    }
}
