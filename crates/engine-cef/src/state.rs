//! Everything the engine remembers. It lives on the UI thread of the main process.
//!
//! CEF calls back while it is called. No borrow of a field may therefore last until a call to CEF.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::Rc,
    time::Instant,
};

use cef::{Browser, ImplBrowser, ImplBrowserHost, ImplWindow, quit_message_loop};
use meow_core::{
    BrowserAction, ClickTarget, EngineEvent, EventHandler, KeyPress, KeyUse, MenuEntry,
    ProfileEvent, ProfileId, Storage, TabEvent, TabId, WebHooks, WindowEvent, WindowId,
};

#[cfg(target_os = "windows")]
use crate::process::IdentifyWindow;
use crate::{
    CefEngine, Config,
    client::Role,
    context_menu::OpenMenu,
    deliveries::Deliveries,
    first_profile::FirstProfile,
    hidden_page,
    hooks::Hooks,
    inspector::Inspector,
    interface,
    process::{Icon, StartBrowser},
    profile::Profile,
    quiet::{Question, QuietTab},
    release::Release,
    tab::{End, Tab},
    window::BrowserWindow,
};

mod job;
mod layout;
mod new_tabs;
mod windows;

pub(crate) use self::{
    job::{Job, post, post_delayed, remind},
    new_tabs::Link,
};

thread_local! {
    static STATE: RefCell<Option<Rc<State>>> = const { RefCell::new(None) };
}

pub(crate) struct State {
    pub(crate) profiles: RefCell<Vec<Rc<Profile>>>,
    windows: RefCell<Vec<Rc<BrowserWindow>>>,
    pub(crate) tabs: RefCell<Vec<Tab>>,
    /// Closed ones that still download something.
    pub(crate) kept_tabs: RefCell<Vec<Tab>>,
    /// Connections to tabs in which modules run scripts.
    pub(crate) inspectors: RefCell<HashMap<TabId, Inspector>>,
    pub(crate) deliveries: RefCell<Deliveries>,
    /// Calls that Chromium only accepts from its own pages.
    pub(crate) calls: RefCell<Vec<hidden_page::Call>>,
    pub(crate) last_call: Cell<u32>,
    pub(crate) send_opt_out: bool,
    pub(crate) interface_files: interface::Files,
    pub(crate) icon: Icon,
    #[cfg(target_os = "windows")]
    pub(crate) identify_window: IdentifyWindow,
    start: Cell<Option<StartBrowser>>,
    pub(crate) first_profile: FirstProfile,
    last_window_id: Cell<u32>,
    last_tab_id: Cell<u32>,
    expected_tabs: RefCell<Vec<new_tabs::ExpectedTab>>,
    unknown_tabs: RefCell<Vec<new_tabs::UnknownTab>>,
    last_form: Cell<Option<(TabId, Instant)>>,
    /// When the user last ended a page that did not respond.
    pub(crate) ended_page: Cell<Option<Instant>>,
    pub(crate) questions: RefCell<Vec<Question>>,
    pub(crate) last_question: Cell<i32>,
    pub(crate) last_popup: Cell<u32>,
    pub(crate) quiet_tabs: RefCell<Vec<QuietTab>>,
    /// Whether anything played sound so far.
    pub(crate) has_sound: Cell<bool>,
    /// Whether the visible page is asked again soon.
    pub(crate) is_watching: Cell<bool>,
    pub(crate) last_prompt: Cell<u64>,
    open_browsers: Cell<usize>,
    pub(crate) open_menu: RefCell<Option<OpenMenu>>,
    pub(crate) releases: RefCell<Vec<Release>>,
    events: RefCell<VecDeque<EngineEvent>>,
    handler: RefCell<Option<Box<dyn EventHandler>>>,
}

pub(crate) fn prepare(config: Config) {
    let state = State {
        profiles: RefCell::default(),
        windows: RefCell::default(),
        tabs: RefCell::default(),
        kept_tabs: RefCell::default(),
        inspectors: RefCell::default(),
        deliveries: RefCell::default(),
        calls: RefCell::default(),
        last_call: Cell::default(),
        send_opt_out: config.send_opt_out,
        interface_files: config.interface,
        icon: config.icon,
        #[cfg(target_os = "windows")]
        identify_window: config.identify_window,
        start: Cell::new(Some(config.start)),
        first_profile: FirstProfile::new(config.first_profile.as_deref()),
        last_window_id: Cell::default(),
        last_tab_id: Cell::default(),
        expected_tabs: RefCell::default(),
        unknown_tabs: RefCell::default(),
        last_form: Cell::default(),
        ended_page: Cell::default(),
        questions: RefCell::default(),
        last_question: Cell::default(),
        last_popup: Cell::default(),
        quiet_tabs: RefCell::default(),
        has_sound: Cell::default(),
        is_watching: Cell::default(),
        last_prompt: Cell::default(),
        open_browsers: Cell::default(),
        open_menu: RefCell::default(),
        releases: RefCell::default(),
        events: RefCell::default(),
        handler: RefCell::default(),
    };
    STATE.set(Some(Rc::new(state)));
}

/// Releases all objects of CEF, which has to happen before it shuts down.
pub(crate) fn clear() {
    // The core stores what is left, and it holds the state as well.
    let handler = with(|state| state.handler.take()).flatten();
    drop(handler);
    STATE.set(None);
}

/// Runs `action` with the state. Returns none in helper processes, on other threads and at the end.
pub(crate) fn with<T>(action: impl FnOnce(Rc<State>) -> T) -> Option<T> {
    let state = STATE.with_borrow(Option::clone)?;
    Some(action(state))
}

impl State {
    pub(crate) fn start(self: Rc<Self>) {
        if let Some(start) = self.start.take() {
            self.first_profile.watch();
            #[cfg(target_os = "windows")]
            crate::title_bar::begin();
            let handler = start(CefEngine::new(Rc::clone(&self)));
            self.handler.replace(Some(handler));
            self.deliver_events();
        }
    }

    /// Hands an event to the core, after those that are already waiting.
    pub(crate) fn emit(&self, event: EngineEvent) {
        self.events.borrow_mut().push_back(event);
        self.deliver_events();
    }

    pub(crate) fn emit_for_profile(&self, profile: ProfileId, event: ProfileEvent) {
        self.emit(EngineEvent::Profile { profile, event });
    }

    pub(crate) fn emit_for_window(&self, window: WindowId, event: WindowEvent) {
        self.emit(EngineEvent::Window { window, event });
    }

    pub(crate) fn emit_for_tab(&self, tab: TabId, event: TabEvent) {
        self.emit(EngineEvent::Tab { tab, event });
    }

    /// While the core is busy, no key has an effect.
    pub(crate) fn key_use(&self, window: WindowId, key: KeyPress) -> KeyUse {
        let handler = self.handler.try_borrow();
        let handler = handler.as_ref().ok().and_then(|handler| handler.as_ref());
        handler.map_or(KeyUse::Page, |handler| handler.key_use(window, key))
    }

    pub(crate) fn key_of(&self, tab: TabId, action: BrowserAction) -> Option<KeyPress> {
        let handler = self.handler.try_borrow().ok()?;
        handler.as_ref()?.key_of(tab, action)
    }

    pub(crate) fn page_menu(&self, tab: TabId, target: &ClickTarget) -> Vec<MenuEntry> {
        let handler = self.handler.try_borrow();
        let handler = handler.as_ref().ok().and_then(|handler| handler.as_ref());
        handler.map_or_default(|handler| handler.page_menu(tab, target))
    }

    pub(crate) fn search_title(&self, tab: TabId, selection: &str) -> Option<String> {
        let handler = self.handler.try_borrow().ok()?;
        handler.as_ref()?.search_title(tab, selection)
    }

    pub(crate) fn private_link_title(&self, tab: TabId) -> Option<&'static str> {
        let handler = self.handler.try_borrow().ok()?;
        handler.as_ref()?.private_link_title(tab)
    }

    /// Whether a link in this tab leads out of its account, see `EventHandler::leaves_account`.
    pub(crate) fn leaves_account(&self, tab: TabId, page: &str, address: &str) -> bool {
        let handler = self.handler.try_borrow();
        let handler = handler.as_ref().ok().and_then(|handler| handler.as_ref());
        handler.is_some_and(|handler| handler.leaves_account(tab, page, address))
    }

    /// The window for what the page of this tab opens, which the core opens first if necessary. None if it
    /// is busy.
    pub(crate) fn window_for_tabs(&self, opener: TabId) -> Option<WindowId> {
        let own = self.window_of(opener)?;
        if own.app().is_none() {
            return Some(own.id);
        }
        let mut handler = self.handler.try_borrow_mut().ok()?;
        let window = handler.as_mut()?.window_for_tabs(opener);
        drop(handler);
        self.deliver_events();
        window
    }

    fn deliver_events(&self) {
        // The core is busy if an event arises from its own request. The outer call goes on then.
        while let Ok(mut handler) = self.handler.try_borrow_mut()
            && let Some(handler) = handler.as_mut()
        {
            let Some(event) = self.events.borrow_mut().pop_front() else {
                return;
            };
            handler.handle(event);
        }
    }

    pub(crate) fn browser_created(&self, role: Role, hooks: &Hooks, browser: &Browser) {
        self.open_browsers.set(self.open_browsers.get() + 1);
        match role {
            Role::Chrome if self.adopt_window(browser) => {}
            Role::Chrome => {
                if let Some(profile) = self.profile_of_browser(browser) {
                    hooks.follow(&profile.hooks);
                    profile.chrome_windows.borrow_mut().push(browser.clone());
                }
            }
            Role::Tab(tab) => {
                let scripts = hooks.get().map_or_default(WebHooks::isolated_scripts);
                self.inspect(tab, browser, &scripts);
            }
            Role::Interface(_)
            | Role::ExtensionPopup(_)
            | Role::Menu(_)
            | Role::Panel(_)
            | Role::Floating(..)
            | Role::FindBar(_)
            | Role::HiddenPage(_)
            | Role::BackgroundPage(..) => {}
        }
    }

    pub(crate) fn update_isolated_scripts(&self, profile: ProfileId) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        let scripts = profile
            .hooks
            .get()
            .map_or_default(WebHooks::isolated_scripts);
        let tabs: Vec<_> = {
            let tabs = self.tabs.borrow();
            let own = tabs.iter().filter(|tab| tab.owner.profile.id == profile.id);
            own.map(|tab| tab.id).collect()
        };
        for tab in tabs {
            if let Some(browser) = self.tab_browser(tab) {
                self.inspect(tab, &browser, &scripts);
            }
        }
    }

    pub(crate) fn browser_closed(&self, role: Role, browser: &Browser) {
        let other = |known: &Browser| known.identifier() != browser.identifier();
        for window in self.windows.borrow().iter() {
            window.interface_pages.borrow_mut().retain(other);
        }
        match role {
            Role::Chrome => {
                self.miss_window(browser);
                for profile in self.profiles.borrow().iter() {
                    profile.chrome_windows.borrow_mut().retain(other);
                }
            }
            Role::Tab(id) => self.forget_tab(id),
            Role::Interface(_)
            | Role::ExtensionPopup(_)
            | Role::Menu(_)
            | Role::Panel(_)
            | Role::Floating(..)
            | Role::FindBar(_)
            | Role::HiddenPage(_)
            | Role::BackgroundPage(..) => {}
        }
        self.end_downloads_of(browser);
        self.deliveries.borrow_mut().forget(browser.identifier());
        self.open_browsers.set(self.open_browsers.get() - 1);
        self.quit_if_unused();
    }

    /// Ends the engine once the last profile and all browsers are gone.
    pub(crate) fn quit_if_unused(&self) {
        if self.open_browsers.get() == 0 && self.profiles.borrow().is_empty() {
            quit_message_loop();
        }
    }

    pub(crate) fn remove_tab(&self, id: TabId) -> Option<Tab> {
        let inspector = self.inspectors.borrow_mut().remove(&id);
        drop(inspector);
        self.forget_quiet(id);
        drop(self.take_unknown_tab(id));
        let mut tabs = self.tabs.borrow_mut();
        let index = tabs.iter().position(|tab| tab.id == id)?;
        Some(tabs.remove(index))
    }

    pub(crate) fn forget_tab(&self, id: TabId) {
        let kept = self.forget_kept_tab(id);
        let Some(tab) = kept.or_else(|| self.remove_tab(id)) else {
            return self.emit_for_tab(id, TabEvent::Closed);
        };
        if let Some(window) = tab.window
            && window.is_closed() == 0
        {
            window.close();
        }
        let event = match tab.end {
            Some(End::Unload) => TabEvent::Unloaded,
            _ => TabEvent::Closed,
        };
        // The core does not know the kept ones any more.
        self.emit_for_tab(id, event);
        if tab.storage == Storage::Accounts {
            self.miss_kept_tab(&tab.owner.profile);
        }
    }

    pub(crate) fn close_tab(&self, id: TabId, force: bool) {
        self.end_quiet(id);
        self.dismiss_dialogs(id);
        self.with_tab(id, |tab| tab.end = Some(End::Close));
        if !self.keep_tab(id, force)
            && let Some(browser) = self.tab_browser(id)
        {
            close_browser(&browser, force);
        }
    }
}

pub(crate) fn close_browser(browser: &Browser, force: bool) {
    if let Some(host) = browser.host() {
        host.close_browser(force.into());
    }
}
