//! A browser with an engine that only writes down what it is asked for.

use std::{
    cell::{Cell, RefCell},
    ffi::OsString,
    mem::take,
    path::Path,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use meow_module_api::{
    ApiVersion, Manifest, Module, ModuleEntry,
    contribute::{Contributions, Setting},
    network::{FetchId, FetchRequest},
    settings::SettingKind,
    tabs::Timestamp,
};
use meow_ui_protocol::{Anchor, ExtensionId};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::{
    Application, ConnectionPrivacy, DownloadId, DownloadRequest, DownloadSettings, Engine,
    EngineEvent, Environment, EventHandler, Folders, Insets, Key, KeyPress, Launch, Menu,
    ModulePlace, NewProfile, PageCommand, Platform, Preparation, ProfileEvent, ProfileId, Reminder,
    RestartReason, Sites, TabEvent, TabId, UpdateService, UpdateSettings, UpdateStatus,
    WebsitePrivacy, WindowContent, WindowEvent, WindowId, WindowState,
    add_ons::testing::TestRunner, file_opener::NoFiles, modules::NoClipboard,
};

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(1_000_000_000) };
}

/// Lets this many milliseconds pass.
pub(super) fn wait(milliseconds: u64) {
    NOW.set(NOW.get() + milliseconds);
}

/// Records what the browser asks for.
#[derive(Default)]
pub(super) struct Log {
    calls: Vec<String>,
    messages: Vec<(WindowId, Value)>,
    pub(super) profiles: Vec<NewProfile>,
    /// The folder name of the profile that never closes completely.
    pub(super) kept: Option<OsString>,
    last_window: u32,
    last_tab: u32,
}

/// What an earlier Meow hands over.
pub(super) const PASSWORD: &str = "correct horse";

#[derive(Clone, Default)]
pub(super) struct FakeEngine(pub(super) Rc<RefCell<Log>>);

impl FakeEngine {
    fn log(&self, call: String) {
        self.0.borrow_mut().calls.push(call);
    }
}

impl Engine for FakeEngine {
    fn open_profile(&self, profile: NewProfile) {
        self.0.borrow_mut().profiles.push(profile);
    }
    fn close_profile(&self, profile: ProfileId) {
        self.log(format!("close profile {}", profile.0));
    }
    fn await_release(&self, profile: ProfileId, _folder: &Path) {
        self.log(format!("await release of {}", profile.0));
    }
    fn keeps_open(&self, folder: &Path) -> bool {
        let kept = self.0.borrow().kept.clone();
        kept.is_some() && folder.file_name() == kept.as_deref()
    }
    fn can_protect_profiles(&self) -> bool {
        true
    }
    fn set_dark(&self, _profile: ProfileId, _dark: bool) {}
    fn set_website_privacy(&self, _profile: ProfileId, privacy: &WebsitePrivacy) {
        self.log(format!("cookies {}", privacy.block_third_party_cookies));
    }
    fn set_connection_privacy(&self, _privacy: &ConnectionPrivacy) {
        self.log("connections".to_owned());
    }
    fn waker(&self, _profile: ProfileId) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
    fn application_waker(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
    fn remind(&self, _profile: ProfileId, _reminder: Reminder, _delay: Duration) {}
    fn update_isolated_scripts(&self, _profile: ProfileId) {}
    fn set_extension_enabled(&self, _profile: ProfileId, extension: &ExtensionId, enabled: bool) {
        self.log(format!("enable {} {enabled}", extension.0));
    }
    fn fetch(&self, profile: ProfileId, _id: FetchId, request: FetchRequest, _sites: Sites) {
        self.log(format!("fetch {} in {}", request.url, profile.0));
    }
    fn cancel_fetch(&self, _profile: ProfileId, _id: FetchId) {}
    fn set_download_settings(&self, _profile: ProfileId, settings: &DownloadSettings) {
        self.log(format!("downloads {:?}", settings.folder));
    }
    fn control_download(&self, profile: ProfileId, id: DownloadId, request: DownloadRequest) {
        self.log(format!("{request:?} {} in {}", id.0, profile.0));
    }

    fn open_window(&self, profile: ProfileId, content: WindowContent) -> WindowId {
        self.log(match content {
            WindowContent::Browser => format!("open window in {}", profile.0),
            WindowContent::ProfileChoice => "ask for a profile".to_owned(),
        });
        let mut log = self.0.borrow_mut();
        log.last_window += 1;
        WindowId(log.last_window)
    }
    fn show_window(&self, window: WindowId) {
        self.log(format!("show window {}", window.0));
    }
    fn focus_window(&self, window: WindowId) {
        self.log(format!("focus window {}", window.0));
    }
    fn minimize_window(&self, window: WindowId) {
        self.log(format!("minimize {}", window.0));
    }
    fn toggle_maximize_window(&self, window: WindowId) {
        self.log(format!("maximize {}", window.0));
    }
    fn close_window(&self, window: WindowId) {
        self.log(format!("close window {}", window.0));
    }
    fn discard_window(&self, window: WindowId) {
        self.log(format!("discard window {}", window.0));
    }
    fn set_page_insets(&self, _window: WindowId, insets: Insets) {
        self.log(format!("top {}", insets.top));
    }
    fn focus_interface(&self, window: WindowId) {
        self.log(format!("focus interface {}", window.0));
    }
    fn send_to_interface(&self, window: WindowId, message: &str) {
        let message = serde_json::from_str(message).unwrap();
        self.0.borrow_mut().messages.push((window, message));
    }
    fn open_extension_popup(&self, _window: WindowId, extension: &ExtensionId, _anchor: Anchor) {
        self.log(format!("popup {}", extension.0));
    }
    fn open_menu(&self, window: WindowId, menu: Menu, _anchor: Anchor) {
        self.log(format!("menu {menu:?} in {}", window.0));
    }
    fn open_panel(&self, window: WindowId, address: &str, _anchor: Anchor) {
        self.log(format!("panel {address} in {}", window.0));
    }
    fn send_to_module_page(&self, place: ModulePlace, module: &str, message: &str) {
        self.log(format!("to {module} in {place:?}: {message}"));
    }
    fn close_popup(&self, window: WindowId) {
        self.log(format!("close popup in {}", window.0));
    }
    fn remove_extension(&self, _window: WindowId, extension: &ExtensionId) {
        self.log(format!("remove {}", extension.0));
    }

    fn next_tab_id(&self) -> TabId {
        let mut log = self.0.borrow_mut();
        log.last_tab += 1;
        TabId(log.last_tab)
    }
    fn open_tab(&self, _tab: TabId, window: WindowId, address: &str) {
        self.log(format!("open {address} in {}", window.0));
    }
    fn close_tab(&self, tab: TabId) {
        self.log(format!("close {}", tab.0));
    }
    fn show_tab(&self, tab: TabId) {
        self.log(format!("show {}", tab.0));
    }
    fn navigate(&self, tab: TabId, address: &str) {
        self.log(format!("navigate {} {address}", tab.0));
    }
    fn go_back(&self, tab: TabId) {
        self.log(format!("back {}", tab.0));
    }
    fn go_forward(&self, tab: TabId) {
        self.log(format!("forward {}", tab.0));
    }
    fn reload(&self, tab: TabId) {
        self.log(format!("reload {}", tab.0));
    }
    fn reload_unless_edited(&self, tab: TabId) {
        self.log(format!("reload {} unless edited", tab.0));
    }
    fn ask_if_unused(&self, tab: TabId) {
        self.log(format!("ask {}", tab.0));
    }
    fn sleep_tab(&self, tab: TabId) {
        self.log(format!("sleep {}", tab.0));
    }
    fn close_quietly(&self, tab: TabId) {
        self.log(format!("close {} quietly", tab.0));
    }
    fn stop(&self, tab: TabId) {
        self.log(format!("stop {}", tab.0));
    }
    fn download(&self, tab: TabId, address: &str) {
        self.log(format!("download {address} in {}", tab.0));
    }
    fn run_in_page(&self, tab: TabId, module: &str, _sites: Sites, _command: PageCommand) {
        self.log(format!("run in {} for {module}", tab.0));
    }
}

/// The place of a button, as the interface describes it.
pub(super) fn anchor() -> Value {
    json!({"button": {"x": 0.0, "y": 0.0, "width": 9.0, "height": 9.0}, "pressedAt": null})
}

/// Always has a new version.
impl UpdateService for FakeEngine {
    fn start(&mut self, _settings: &UpdateSettings, _changed: Box<dyn Fn() + Send + Sync>) {}
    fn status(&self) -> UpdateStatus {
        UpdateStatus::Ready {
            version: "9.0.0".to_owned(),
        }
    }
    fn configure(&self, settings: &UpdateSettings) {
        self.log(format!("updates {:?}", settings.mode));
    }
    fn check(&self) {}
    fn install(&self) {}
    fn set_restart(&self, reason: Option<RestartReason>) {
        self.log(format!("restart {reason:?}"));
    }
}

/// A module with one setting.
struct Silent;

impl Module for Silent {}

impl Silent {
    const ENTRY: ModuleEntry = ModuleEntry::new(Self::manifest, || Box::new(Self));

    fn manifest() -> Manifest {
        let kind = SettingKind::Toggle { default: true };
        let german = [("Loud".to_owned(), "Laut".to_owned())];
        Manifest::new("silent", "Silent", "1.0.0", ApiVersion::CURRENT)
            .contributes(Contributions::new().settings([Setting::new("loud", "Loud", kind)]))
            .translations([meow_module_api::Translation::new("de").texts(german)])
    }
}

pub(super) struct Fixture {
    pub(super) browser: Application<FakeEngine>,
    pub(super) engine: FakeEngine,
    /// Comes last, because the browser saves its settings when it is dropped.
    pub(super) folder: Rc<TempDir>,
}

impl Fixture {
    /// A visible window with one tab.
    pub(super) fn new() -> Self {
        Self::with_modules(&[Silent::ENTRY])
    }

    /// A window whose interface is not drawn yet.
    pub(super) fn hidden(arguments: &[&str]) -> Self {
        Self::hidden_with(arguments, &[Silent::ENTRY])
    }

    /// A visible window with one tab and these modules.
    pub(super) fn with_modules(modules: &'static [ModuleEntry]) -> Self {
        let mut fixture = Self::hidden_with(&[], modules);
        fixture.draw(1);
        fixture.take();
        fixture
    }

    fn hidden_with(arguments: &[&str], modules: &'static [ModuleEntry]) -> Self {
        let folder = Rc::new(tempfile::tempdir().unwrap());
        let mut fixture = Self::start_with(folder, arguments, modules);
        let profile = fixture.engine.0.borrow().profiles[0].id;
        fixture.ready(profile);
        fixture
    }

    /// Meow with this data folder, before the engine is ready.
    pub(super) fn start(folder: Rc<TempDir>, arguments: &[&str]) -> Self {
        Self::start_with(folder, arguments, &[Silent::ENTRY])
    }

    fn start_with(
        folder: Rc<TempDir>,
        arguments: &[&str],
        modules: &'static [ModuleEntry],
    ) -> Self {
        let environment = Environment {
            folders: Folders::new(folder.path().to_owned()),
            platform: Platform::Linux,
            language: "en-US".to_owned(),
            version: "0.0.0",
            modules,
            add_ons: &TestRunner,
            clipboard: Arc::new(NoClipboard),
            has_safe_browsing: false,
            clock: || Timestamp(NOW.get()),
            file_opener: &NoFiles,
        };
        let arguments = arguments.iter().map(|argument| (*argument).to_owned());
        let mut launch = Launch::from_arguments(arguments);
        launch.receive_password(|| Ok(PASSWORD.to_owned()));
        let preparation = Preparation::new(environment, launch);
        let engine = FakeEngine::default();
        Self {
            browser: Application::start(engine.clone(), preparation, Box::new(engine.clone())),
            engine,
            folder,
        }
    }

    pub(super) fn ready(&mut self, profile: ProfileId) {
        self.profile(profile, ProfileEvent::Ready);
    }

    pub(super) fn draw(&mut self, window: u32) {
        self.send_from(window, &json!({"type": "resized", "height": 80}));
    }

    pub(super) fn send(&mut self, command: &Value) {
        self.send_from(1, command);
    }

    pub(super) fn send_from(&mut self, window: u32, command: &Value) {
        self.window(window, WindowEvent::InterfaceMessage(command.to_string()));
    }

    pub(super) fn press(&mut self, key: Key) {
        let key = KeyPress {
            key,
            command: true,
            control: false,
            shift: false,
            alt: false,
            alt_graph: false,
        };
        self.window(1, WindowEvent::Shortcut(key));
    }

    /// The user clicks on another window.
    pub(super) fn focus(&mut self, window: u32) {
        let state = WindowState {
            maximized: false,
            focused: true,
        };
        self.window(window, WindowEvent::Changed(state));
    }

    pub(super) fn profile(&mut self, profile: ProfileId, event: ProfileEvent) {
        self.browser.handle(EngineEvent::Profile { profile, event });
    }

    pub(super) fn window(&mut self, window: u32, event: WindowEvent) {
        let window = WindowId(window);
        self.browser.handle(EngineEvent::Window { window, event });
    }

    pub(super) fn tab(&mut self, tab: u32, event: TabEvent) {
        let tab = TabId(tab);
        self.browser.handle(EngineEvent::Tab { tab, event });
    }

    /// Everything the browser did since the last call.
    pub(super) fn take(&self) -> (Vec<String>, Vec<Value>) {
        let mut log = self.engine.0.borrow_mut();
        let messages = take(&mut log.messages).into_iter();
        let messages = messages.map(|(_, message)| message).collect();
        (take(&mut log.calls), messages)
    }

    pub(super) fn calls(&self) -> Vec<String> {
        self.take().0
    }

    /// The windows that got a message of this type since the last call, in order of their numbers.
    pub(super) fn told(&self, kind: &str) -> Vec<u32> {
        let messages = take(&mut self.engine.0.borrow_mut().messages);
        let told = messages
            .iter()
            .filter(|(_, message)| message["type"] == kind);
        let mut told: Vec<_> = told.map(|(window, _)| window.0).collect();
        told.sort_unstable();
        told
    }
}
