//! A second storage in the same profile, in which websites know the user by another account.
//!
//! It is what a private window of Chrome uses. Only this one shares the extensions of the profile, together with
//! what they stored, and lets them work with its tabs. CEF cannot create it, so Chrome opens such a window, which
//! never appears. It stays open for as long as the storage is needed: without a page, Chromium ends the storage.
//!
//! CEF looks at every context that it knows whenever it looks for one, and crashes if Chromium has ended one of
//! them. Every reference to a browser counts, too. So nothing outside of [`SecondStorage`] gets the context for
//! longer than a call, and it lets go of the context before the window closes.

mod context;
mod cookies;
mod exchange;
mod network;
mod news;
mod places;
mod state;
mod steps;
mod window;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use cef::{
    Browser, ImplBrowser, ImplBrowserHost, ImplRequestContext, Registration, RequestContext,
};
use meow_core::{AccountStorage, Domain, Extent, ProfileId, Storage, TabId, WebsiteData, WindowId};
use serde_json::{Value, json};

pub(crate) use self::news::News;
use self::{exchange::Exchange, news::Answers, places::Place};
use crate::{CefEngine, hooks::Hooks, profile::Profile, state::close_browser};

/// The smallest files of the pages that may do this.
pub(crate) const EXTENSIONS_PAGE: &str = "chrome://extensions/strings.m.js";
pub(crate) const WINDOWS_PAGE: &str = "chrome://bookmarks/strings.m.js";

/// Extensions only work there with a permission for private windows. An extension starts anew when it gets that,
/// and has to run before the first page opens. Windows of Meow that are private do not know any extension.
pub(crate) const ALLOW_EXTENSIONS: &str = "(async () => {
    const { developerPrivate } = chrome;
    const all = await developerPrivate.getExtensionsInfo();
    const missing = all.filter(({ incognitoAccess: { isEnabled, isActive } }) => isEnabled && !isActive);
    const starting = new Set();
    let finish;
    const isStarted = new Promise((resolve) => { finish = resolve; });
    developerPrivate.onItemStateChanged.addListener(({ item_id, event_type }) => {
        if (event_type === 'SERVICE_WORKER_STARTED') starting.delete(item_id);
        if (starting.size === 0) finish();
    });
    for (const { id, state, views } of missing) {
        const hasWorker = views.some(({ type }) => type === 'EXTENSION_SERVICE_WORKER_BACKGROUND');
        if (state === 'ENABLED' && hasWorker) starting.add(id);
    }
    if (starting.size === 0) finish();
    for (const { id: extensionId } of missing) {
        await developerPrivate.updateExtensionConfiguration({ extensionId, incognitoAccess: true });
    }
    await Promise.race([isStarted, new Promise((resolve) => setTimeout(resolve, 3000))]);
})()";
pub(crate) const OPEN_WINDOW: &str = "chrome.windows.create({
    incognito: true, type: 'popup', focused: false, url: 'about:blank',
}).then(() => null)";

/// Meow answers this address of every website itself, with a page that contains nothing.
const EMPTY_PAGE: &str = "/.meow-empty-page";

pub(crate) fn is_empty_page(address: &str) -> bool {
    address.ends_with(EMPTY_PAGE)
}

/// How long Chrome may take to notice that Meow shows another tab. Until then, extensions open the next tab
/// in the storage of the former one.
const NOTICE_TIME: Duration = Duration::from_secs(2);

/// What a profile knows about its second storage.
#[derive(Default)]
pub(crate) struct Accounts {
    storage: RefCell<Option<SecondStorage>>,
    /// Whether the next window of Chrome is the one that keeps the storage.
    is_expected: Cell<bool>,
    exchange: RefCell<Option<Exchange>>,
    last_message: Cell<i32>,
    places: RefCell<BTreeSet<Place>>,
    /// Origins whose databases changed since they were read.
    changed: RefCell<BTreeSet<String>>,
    /// What tells whether a website changed since it was read.
    digests: RefCell<BTreeMap<Domain, u64>>,
    /// When an extension last opened a tab from one with another account.
    last_opened: Cell<Option<Instant>>,
}

/// The storage as long as it exists, see above.
struct SecondStorage {
    context: Option<RequestContext>,
    window: Browser,
    /// CEF reports to the observer as long as this exists.
    registration: Option<Registration>,
}

impl SecondStorage {
    fn new(profile: ProfileId, hooks: &Hooks, window: &Browser) -> Option<Self> {
        let host = window.host()?;
        let mut observer = Answers::new(profile);
        Some(Self {
            context: Some(context::follow(&host.request_context()?, hooks)?),
            window: window.clone(),
            registration: host.add_dev_tools_message_observer(Some(&mut observer)),
        })
    }
}

impl Drop for SecondStorage {
    fn drop(&mut self) {
        self.registration = None;
        self.context = None;
        close_browser(&self.window, true);
    }
}

impl Accounts {
    pub(crate) fn is_open(&self) -> bool {
        self.storage.borrow().is_some()
    }

    /// Lends the context for one call of CEF. None if there is no second storage.
    pub(crate) fn with_context<T>(
        &self,
        action: impl FnOnce(&mut RequestContext) -> T,
    ) -> Option<T> {
        let context = self.storage.borrow().as_ref()?.context.clone();
        context.as_ref()?;
        context.map(|mut context| action(&mut context))
    }

    pub(crate) fn has(&self, context: &RequestContext) -> bool {
        self.with_context(|own| context.is_sharing_with(Some(own)) != 0) == Some(true)
    }

    pub(crate) fn is_used_by(&self, browser: &Browser) -> bool {
        let context = browser.host().and_then(|host| host.request_context());
        context.is_some_and(|context| self.has(&context))
    }

    pub(crate) fn note_opened(&self) {
        self.last_opened.set(Some(Instant::now()));
    }

    /// Whether Chrome may still believe that the user looks at a tab with another account.
    pub(crate) fn has_just_opened(&self) -> bool {
        let last = self.last_opened.get();
        last.is_some_and(|last| last.elapsed() < NOTICE_TIME)
    }

    fn is_window(&self, browser: &Browser) -> bool {
        let storage = self.storage.borrow();
        let window = storage.as_ref().map(|storage| storage.window.identifier());
        window == Some(browser.identifier())
    }

    /// Asks the hidden window something and returns the number of the answer.
    fn ask(&self, method: &str, parameters: &Value) -> Option<i32> {
        let window = self.storage.borrow().as_ref()?.window.clone();
        let id = self.last_message.get().wrapping_add(1);
        self.last_message.set(id);
        let message = json!({ "id": id, "method": method, "params": parameters });
        window
            .host()?
            .send_dev_tools_message(Some(message.to_string().as_bytes()));
        Some(id)
    }

    /// Notes where a document can store something.
    fn note(&self, place: Place) {
        let origin = place.is_page().then(|| place.origin.clone());
        let is_new = self.places.borrow_mut().insert(place);
        if let Some(origin) = origin.filter(|_| is_new) {
            self.ask(
                "Storage.trackIndexedDBForOrigin",
                &json!({ "origin": origin }),
            );
        }
    }

    /// Gives up the storage and everything in it.
    pub(crate) fn end(&self) {
        self.is_expected.set(false);
        drop(self.exchange.take());
        self.places.borrow_mut().clear();
        self.changed.borrow_mut().clear();
        self.digests.borrow_mut().clear();
        // CEF calls back while the window closes.
        let storage = self.storage.take();
        drop(storage);
    }
}

impl Profile {
    /// Lends the context for one call of CEF.
    pub(crate) fn with_context_of<T>(
        &self,
        storage: Storage,
        action: impl Fn(&mut RequestContext) -> T,
    ) -> T {
        let own = match storage {
            Storage::Profile => None,
            Storage::Accounts => self.accounts.with_context(&action),
        };
        own.unwrap_or_else(|| action(&mut self.context()))
    }

    pub(crate) fn for_each_storage(&self, action: impl Fn(&mut RequestContext)) {
        action(&mut self.context());
        self.accounts.with_context(action);
    }

    pub(crate) fn storage_of(&self, browser: &Browser) -> Storage {
        if self.accounts.is_used_by(browser) {
            Storage::Accounts
        } else {
            Storage::Profile
        }
    }
}

impl AccountStorage for CefEngine {
    fn can_separate_accounts(&self) -> bool {
        window::can_hide()
    }

    fn unload_tab(&self, tab: TabId) {
        self.state.unload_tab(tab);
    }

    fn read_accounts(&self, profile: ProfileId, websites: Vec<Domain>, extent: Extent) {
        if let Some(profile) = self.state.profile(profile) {
            if extent == Extent::Unsaved {
                profile.accounts.digests.borrow_mut().clear();
            }
            let exchange = Exchange::read(websites, extent);
            self.state.begin_exchange(&profile, exchange);
        }
    }

    fn replace_accounts(&self, profile: ProfileId, kept: Vec<Domain>, added: Vec<WebsiteData>) {
        if let Some(profile) = self.state.profile(profile) {
            let is_open = profile.accounts.is_open();
            let exchange = Exchange::replace(kept, added, is_open);
            self.state.begin_exchange(&profile, exchange);
        }
    }

    fn show_nothing(&self, window: WindowId) {
        self.state.show_nothing(window);
    }

    fn drop_accounts(&self, profile: ProfileId) {
        if let Some(profile) = self.state.profile(profile) {
            for browser in self.state.kept_browsers_in(&profile, Storage::Accounts) {
                close_browser(&browser, true);
            }
            profile.accounts.end();
        }
    }
}
