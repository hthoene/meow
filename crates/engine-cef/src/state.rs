//! Everything the engine remembers. It lives on the UI thread of the main process.
//!
//! CEF calls back while it is called. No borrow of a field may therefore last until a call to CEF.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::Rc,
    sync::Arc,
    time::Instant,
};

use cef::{
    Browser, ImplBrowser, ImplBrowserHost, ImplTask, ImplWindow, Task, ThreadId, WrapTask,
    post_delayed_task, quit_message_loop, rc::Rc as _, wrap_task,
};
use meow_core::{
    ClickTarget, EngineEvent, EventHandler, Extension, KeyPress, MenuEntry, ProfileEvent,
    ProfileId, TabEvent, TabId, WebHooks, WindowEvent, WindowId,
};

use crate::{
    CefEngine, Config,
    client::Role,
    context_menu::OpenMenu,
    extensions,
    hooks::Hooks,
    inspector::Inspector,
    interface, manage, popup,
    process::{Icon, StartBrowser},
    profile::Profile,
    quiet::{Question, QuietTab},
    tab::Tab,
    window::BrowserWindow,
};

mod layout;
mod new_tabs;
mod windows;

pub(crate) use self::new_tabs::Link;

thread_local! {
    static STATE: RefCell<Option<Rc<State>>> = const { RefCell::new(None) };
}

pub(crate) struct State {
    pub(crate) profiles: RefCell<Vec<Rc<Profile>>>,
    windows: RefCell<Vec<Rc<BrowserWindow>>>,
    pub(crate) tabs: RefCell<Vec<Tab>>,
    /// Connections to tabs in which modules run scripts.
    pub(crate) inspectors: RefCell<HashMap<TabId, Inspector>>,
    /// Changes of extensions that are being made.
    pub(crate) changes: RefCell<Vec<manage::Running>>,
    pub(crate) last_change: Cell<u32>,
    pub(crate) send_opt_out: bool,
    pub(crate) google_key: Option<&'static str>,
    pub(crate) interface_files: interface::Files,
    pub(crate) icon: Icon,
    start: Cell<Option<StartBrowser>>,
    last_window_id: Cell<u32>,
    last_tab_id: Cell<u32>,
    expected_tabs: RefCell<Vec<new_tabs::ExpectedTab>>,
    unknown_tabs: RefCell<Vec<new_tabs::UnknownTab>>,
    last_form: Cell<Option<(TabId, Instant)>>,
    pub(crate) questions: RefCell<Vec<Question>>,
    pub(crate) last_question: Cell<i32>,
    pub(crate) quiet_tabs: RefCell<Vec<QuietTab>>,
    /// Running downloads with the tab they come from.
    pub(crate) downloads: RefCell<Vec<(u32, TabId)>>,
    open_browsers: Cell<usize>,
    pub(crate) open_menu: RefCell<Option<OpenMenu>>,
    events: RefCell<VecDeque<EngineEvent>>,
    handler: RefCell<Option<Box<dyn EventHandler>>>,
}

pub(crate) fn prepare(config: Config) {
    let state = State {
        profiles: RefCell::default(),
        windows: RefCell::default(),
        tabs: RefCell::default(),
        inspectors: RefCell::default(),
        changes: RefCell::default(),
        last_change: Cell::default(),
        send_opt_out: config.send_opt_out,
        google_key: config.google_key,
        interface_files: config.interface,
        icon: config.icon,
        start: Cell::new(Some(config.start)),
        last_window_id: Cell::default(),
        last_tab_id: Cell::default(),
        expected_tabs: RefCell::default(),
        unknown_tabs: RefCell::default(),
        last_form: Cell::default(),
        questions: RefCell::default(),
        last_question: Cell::default(),
        quiet_tabs: RefCell::default(),
        downloads: RefCell::default(),
        open_browsers: Cell::default(),
        open_menu: RefCell::default(),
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

    pub(crate) fn uses_key(&self, window: WindowId, key: KeyPress) -> bool {
        let handler = self.handler.try_borrow();
        let handler = handler.as_ref().ok().and_then(|handler| handler.as_ref());
        handler.map_or(key.is_shortcut(), |handler| handler.uses_key(window, key))
    }

    pub(crate) fn page_menu(&self, tab: TabId, target: &ClickTarget) -> Vec<MenuEntry> {
        let handler = self.handler.try_borrow();
        let handler = handler.as_ref().ok().and_then(|handler| handler.as_ref());
        handler.map_or_default(|handler| handler.page_menu(tab, target))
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
            | Role::ExtensionChange(_) => {}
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
                for profile in self.profiles.borrow().iter() {
                    profile.chrome_windows.borrow_mut().retain(other);
                }
            }
            Role::Tab(id) => self.forget_tab(id),
            Role::Interface(_)
            | Role::ExtensionPopup(_)
            | Role::Menu(_)
            | Role::Panel(_)
            | Role::ExtensionChange(_) => {}
        }
        self.open_browsers.set(self.open_browsers.get() - 1);
        self.quit_if_unused();
    }

    /// Ends the engine once the last profile and all browsers are gone.
    pub(crate) fn quit_if_unused(&self) {
        if self.open_browsers.get() == 0 && self.profiles.borrow().is_empty() {
            quit_message_loop();
        }
    }

    fn forget_tab(&self, id: TabId) {
        let inspector = self.inspectors.borrow_mut().remove(&id);
        drop(inspector);
        self.forget_quiet(id);
        drop(self.take_unknown_tab(id));
        let tab = {
            let mut tabs = self.tabs.borrow_mut();
            let index = tabs.iter().position(|tab| tab.id == id);
            index.map(|index| tabs.remove(index))
        };
        if let Some(window) = tab.and_then(|tab| tab.window)
            && window.is_closed() == 0
        {
            window.close();
        }
        self.emit_for_tab(id, TabEvent::Closed);
    }

    pub(crate) fn close_tab(&self, id: TabId, force: bool) {
        self.end_quiet(id);
        if let Some(browser) = self.tab_browser(id) {
            close_browser(&browser, force);
        }
    }

    /// Asks the core for a new tab next to what `browser` shows.
    pub(crate) fn request_tab(
        &self,
        role: Role,
        browser: &Browser,
        address: String,
        foreground: bool,
    ) {
        if let Some(window) = self.window_of_role(role) {
            let event = WindowEvent::TabRequested {
                address,
                foreground,
            };
            self.emit_for_window(window.id, event);
        } else if let Some(profile) = self.profile_of_browser(browser) {
            let event = ProfileEvent::TabRequested {
                address,
                foreground,
            };
            self.emit_for_profile(profile.id, event);
        }
    }

    /// Closes a new tab in a window of Chrome. It moves to Meow, unless Chrome only opened it because
    /// of an installation.
    fn take_over_new_tab(&self, browser: &Browser) {
        let profile = self.profile_of_browser(browser);
        close_browser(browser, true);
        if let Some(profile) = profile.filter(|profile| !extensions::has_just_changed(profile)) {
            let event = ProfileEvent::TabRequested {
                address: String::new(),
                foreground: true,
            };
            self.emit_for_profile(profile.id, event);
        }
    }
}

pub(crate) fn close_browser(browser: &Browser, force: bool) {
    if let Some(host) = browser.host() {
        host.close_browser(force.into());
    }
}

/// Work for the UI thread that has to wait until CEF is done with the current call.
#[derive(Clone)]
pub(crate) enum Job {
    BeginProfile(ProfileId),
    Layout(WindowId),
    HideBackground,
    ReportWindow(WindowId),
    ShowPopup(WindowId),
    ClosePopup(WindowId),
    FindExtensions(ProfileId),
    ReportExtensions(ProfileId, Vec<Extension>),
    TakeOverNewTab(Browser),
    FinishChange(u32, manage::Outcome),
    ExpireChange(u32),
    DropQuestion(i32),
    EndQuiet(TabId, i32),
    ReportOpened(TabId),
    /// Reports what happened on another thread.
    Emit(Arc<dyn Fn() -> EngineEvent>),
}

pub(crate) fn post(job: Job) {
    post_delayed(job, 0);
}

/// Can be called on every thread.
pub(crate) fn post_delayed(job: Job, delay_milliseconds: i64) {
    post_delayed_task(
        ThreadId::UI,
        Some(&mut RunJob::new(job)),
        delay_milliseconds,
    );
}

impl State {
    /// What it is for may be gone by now.
    fn run(&self, job: &Job) {
        let for_window = |id: &WindowId, action: fn(&Self, &BrowserWindow)| {
            if let Some(window) = self.window(*id) {
                action(self, &window);
            }
        };
        match job {
            Job::BeginProfile(id) => self.begin_profile(*id),
            Job::Layout(id) => for_window(id, Self::layout),
            Job::HideBackground => self.hide_background(),
            Job::ReportWindow(id) => for_window(id, Self::report_window),
            Job::ShowPopup(id) => for_window(id, |_, window| popup::show(window)),
            Job::ClosePopup(id) => for_window(id, |_, window| popup::close(window)),
            Job::FindExtensions(id) => {
                if let Some(profile) = self.profile(*id) {
                    extensions::find(&profile);
                }
            }
            Job::ReportExtensions(id, extensions) => {
                let event = ProfileEvent::ExtensionsChanged(extensions.clone());
                self.emit_for_profile(*id, event);
            }
            Job::TakeOverNewTab(browser) => self.take_over_new_tab(browser),
            Job::FinishChange(number, outcome) => self.finish_change(*number, *outcome),
            Job::ExpireChange(number) => self.expire_change(*number),
            Job::DropQuestion(number) => self.receive_answer(*number, true),
            Job::EndQuiet(tab, number) => self.expire_quiet(*tab, *number),
            Job::ReportOpened(id) => self.report_unknown_tab(*id),
            Job::Emit(event) => self.emit(event()),
        }
    }
}

wrap_task! {
    struct RunJob {
        job: Job,
    }

    impl Task {
        fn execute(&self) {
            with(|state| state.run(&self.job));
        }
    }
}
