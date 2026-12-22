//! Everything the engine remembers. It lives on the UI thread of the main process.
//!
//! CEF calls back while it is called. No borrow of a field may therefore last until a call to CEF.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use cef::{
    Browser, BrowserView, ImplBrowser, ImplBrowserHost, ImplTask, ImplView, ImplWindow,
    Registration, Task, ThreadId, Urlrequest, View, Window, WrapTask, post_delayed_task,
    quit_message_loop, rc::Rc as _, wrap_task,
};
use meow_core::{EngineEvent, EventHandler, Extension, Insets, Rect as Anchor, TabId, WindowState};
use meow_module_api::network::FetchId;

use crate::{
    CefEngine, Config, bridge,
    client::Role,
    extensions,
    inspector::Inspector,
    interface, manage, popup,
    process::{Icon, StartBrowser},
    tab::Tab,
    web_requests, window,
};

mod layout;
mod new_tabs;

/// Chrome opens its windows for an installed extension within this time.
const INSTALLATION: Duration = Duration::from_secs(5);

thread_local! {
    static STATE: RefCell<Option<Rc<State>>> = const { RefCell::new(None) };
}

pub(crate) struct State {
    pub(crate) tabs: RefCell<Vec<Tab>>,
    pub(crate) popup: RefCell<Option<Window>>,
    pub(crate) popup_anchor: Cell<Option<Anchor>>,
    pub(crate) popup_is_loaded: Cell<bool>,
    pub(crate) popup_size: Cell<Option<(i32, i32)>>,
    /// CEF reports to the observer as long as this exists.
    pub(crate) click_observer: RefCell<Option<Registration>>,
    /// Connections to tabs in which modules run scripts.
    pub(crate) inspectors: RefCell<HashMap<TabId, Inspector>>,
    /// Running requests of modules.
    pub(crate) fetches: RefCell<HashMap<FetchId, Urlrequest>>,
    /// Changes of extensions that are being made.
    pub(crate) changes: RefCell<Vec<manage::Running>>,
    pub(crate) last_change: Cell<u32>,
    pub(crate) send_opt_out: bool,
    profile: PathBuf,
    interface_files: interface::Files,
    pub(crate) icon: Icon,
    start: Cell<Option<StartBrowser>>,
    window: RefCell<Option<Window>>,
    interface: RefCell<Option<View>>,
    /// Browsers that show a page of the interface.
    interface_pages: RefCell<Vec<Browser>>,
    /// Windows that Chrome opened on its own.
    chrome_windows: RefCell<Vec<Browser>>,
    active: Cell<Option<TabId>>,
    insets: Cell<Insets>,
    last_tab_id: Cell<u32>,
    expected_tabs: RefCell<Vec<new_tabs::ExpectedTab>>,
    open_browsers: Cell<usize>,
    extensions: Cell<Option<Registration>>,
    extensions_expected: Cell<bool>,
    extensions_changed: Cell<Option<Instant>>,
    events: RefCell<VecDeque<EngineEvent>>,
    handler: RefCell<Option<Box<dyn EventHandler>>>,
}

pub(crate) fn prepare(config: Config) {
    let state = State {
        tabs: RefCell::default(),
        popup: RefCell::default(),
        popup_anchor: Cell::default(),
        popup_is_loaded: Cell::default(),
        popup_size: Cell::default(),
        click_observer: RefCell::default(),
        inspectors: RefCell::default(),
        fetches: RefCell::default(),
        changes: RefCell::default(),
        last_change: Cell::default(),
        send_opt_out: config.send_opt_out,
        profile: config.profile,
        interface_files: config.interface,
        icon: config.icon,
        start: Cell::new(Some(config.start)),
        window: RefCell::default(),
        interface: RefCell::default(),
        interface_pages: RefCell::default(),
        chrome_windows: RefCell::default(),
        active: Cell::default(),
        insets: Cell::default(),
        last_tab_id: Cell::default(),
        expected_tabs: RefCell::default(),
        open_browsers: Cell::default(),
        extensions: Cell::default(),
        extensions_expected: Cell::default(),
        extensions_changed: Cell::default(),
        events: RefCell::default(),
        handler: RefCell::default(),
    };
    STATE.set(Some(Rc::new(state)));
}

/// Releases all objects of CEF, which has to happen before it shuts down.
pub(crate) fn clear() {
    STATE.set(None);
}

/// Runs `action` with the state. Returns none in helper processes, on other threads and at the end.
pub(crate) fn with<T>(action: impl FnOnce(Rc<State>) -> T) -> Option<T> {
    let state = STATE.with_borrow(Option::clone)?;
    Some(action(state))
}

impl State {
    pub(crate) fn start(self: Rc<Self>) {
        interface::serve(self.interface_files);
        window::create();
        self.extensions.set(extensions::watch());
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

    pub(crate) fn window(&self) -> Option<Window> {
        self.window.borrow().clone()
    }

    pub(crate) fn set_window(&self, window: &Window) {
        self.window.replace(Some(window.clone()));
    }

    pub(crate) fn set_interface(&self, view: Option<View>) {
        self.interface.replace(view);
    }

    pub(crate) fn interface(&self) -> Option<View> {
        self.interface.borrow().clone()
    }

    pub(crate) fn active_tab(&self) -> Option<TabId> {
        self.active.get()
    }

    pub(crate) fn clear_window(&self) {
        self.window.take();
        self.interface.take();
    }

    pub(crate) fn focus_interface(&self) {
        if let (Some(window), Some(interface)) = (self.window(), self.interface()) {
            window.activate();
            interface.request_focus();
        }
    }

    pub(crate) fn add_interface_page(&self, browser: &Browser) {
        let mut pages = self.interface_pages.borrow_mut();
        if !pages
            .iter()
            .any(|page| page.identifier() == browser.identifier())
        {
            pages.push(browser.clone());
        }
    }

    pub(crate) fn send_to_interface(&self, message: &str) {
        let pages = self.interface_pages.borrow().clone();
        for frame in pages.iter().filter_map(ImplBrowser::main_frame) {
            bridge::deliver(&frame, message);
        }
    }

    pub(crate) fn tab_view(&self, id: TabId) -> Option<BrowserView> {
        let tabs = self.tabs.borrow();
        let tab = tabs.iter().find(|tab| tab.id == id)?;
        Some(tab.view.clone())
    }

    pub(crate) fn browser_created(&self, role: Role, browser: &Browser) {
        self.open_browsers.set(self.open_browsers.get() + 1);
        match role {
            Role::Chrome => self.chrome_windows.borrow_mut().push(browser.clone()),
            Role::Tab(tab) => {
                let hooks = web_requests::hooks();
                let scripts = hooks.map_or_default(meow_core::WebHooks::isolated_scripts);
                self.inspect(tab, browser, &scripts);
            }
            Role::Interface | Role::ExtensionPopup | Role::ExtensionChange(_) => {}
        }
    }

    pub(crate) fn update_isolated_scripts(&self) {
        let Some(hooks) = web_requests::hooks() else {
            return;
        };
        let scripts = hooks.isolated_scripts();
        let tabs: Vec<_> = self.tabs.borrow().iter().map(|tab| tab.id).collect();
        for tab in tabs {
            if let Some(browser) = self.tab_browser(tab) {
                self.inspect(tab, &browser, &scripts);
            }
        }
    }

    pub(crate) fn browser_closed(&self, role: Role, browser: &Browser) {
        let other = |known: &Browser| known.identifier() != browser.identifier();
        self.interface_pages.borrow_mut().retain(other);
        match role {
            Role::Chrome => self.chrome_windows.borrow_mut().retain(other),
            Role::Tab(id) => self.forget_tab(id),
            Role::Interface | Role::ExtensionPopup | Role::ExtensionChange(_) => {}
        }
        self.open_browsers.set(self.open_browsers.get() - 1);
        if self.open_browsers.get() == 0 {
            quit_message_loop();
        }
    }

    fn forget_tab(&self, id: TabId) {
        let inspector = self.inspectors.borrow_mut().remove(&id);
        drop(inspector);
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
        self.emit(EngineEvent::TabClosed(id));
    }

    /// Asks all pages to close. The window follows once none is left.
    pub(crate) fn close_window(&self) {
        popup::close(self);
        self.abandon_changes();
        for browser in self.chrome_windows.borrow().clone() {
            close_browser(&browser, true);
        }
        let tabs: Vec<_> = self.tabs.borrow().iter().map(|tab| tab.id).collect();
        for tab in &tabs {
            self.close_tab(*tab);
        }
        if let Some(window) = self.window().filter(|_| tabs.is_empty()) {
            window.close();
        }
    }

    pub(crate) fn close_tab(&self, id: TabId) {
        if let Some(browser) = self.tab_browser(id) {
            close_browser(&browser, false);
        }
    }

    /// Closes a new tab in a window of Chrome. It moves to Meow, unless Chrome only opened it because
    /// of an installation.
    fn take_over_new_tab(&self, browser: &Browser) {
        close_browser(browser, true);
        let changed = self.extensions_changed.get();
        if changed.is_none_or(|changed| changed.elapsed() > INSTALLATION) {
            self.emit(EngineEvent::TabRequested {
                address: String::new(),
                foreground: true,
            });
        }
    }

    pub(crate) fn expect_extensions(&self) -> bool {
        self.extensions_changed.set(Some(Instant::now()));
        !self.extensions_expected.replace(true)
    }

    fn report_window(&self) {
        let Some(window) = self.window() else { return };
        let mut windows: Vec<Window> = self.popup.borrow().iter().cloned().collect();
        windows.extend(
            self.tabs
                .borrow()
                .iter()
                .filter_map(|tab| tab.window.clone()),
        );
        windows.push(window.clone());
        let focused = windows.iter().any(|window| window.is_active() != 0);
        self.emit(EngineEvent::WindowChanged(WindowState {
            maximized: window.is_maximized() != 0,
            focused,
        }));
    }
}

fn close_browser(browser: &Browser, force: bool) {
    if let Some(host) = browser.host() {
        host.close_browser(force.into());
    }
}

/// Work for the UI thread that has to wait until CEF is done with the current call.
#[derive(Clone)]
pub(crate) enum Job {
    Layout,
    HideBackground,
    ReportWindow,
    ShowPopup,
    ClosePopup,
    FindExtensions,
    ReportExtensions(Vec<Extension>),
    TakeOverNewTab(Browser),
    FinishChange(u32, manage::Outcome),
    ExpireChange(u32),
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

wrap_task! {
    struct RunJob {
        job: Job,
    }

    impl Task {
        fn execute(&self) {
            with(|state| match &self.job {
                Job::Layout => state.layout(),
                Job::HideBackground => state.hide_background(),
                Job::ReportWindow => state.report_window(),
                Job::ShowPopup => popup::show(&state),
                Job::ClosePopup => popup::close(&state),
                Job::FindExtensions => {
                    state.extensions_expected.set(false);
                    extensions::find(&state.profile);
                }
                Job::TakeOverNewTab(browser) => state.take_over_new_tab(browser),
                Job::FinishChange(number, outcome) => state.finish_change(*number, *outcome),
                Job::ExpireChange(number) => state.expire_change(*number),
                Job::Emit(event) => state.emit(event()),
                Job::ReportExtensions(extensions) => {
                    state.emit(EngineEvent::ExtensionsChanged(extensions.clone()));
                }
            });
        }
    }
}
