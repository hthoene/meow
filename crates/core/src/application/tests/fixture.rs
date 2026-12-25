//! A browser with an engine that only writes down what it is asked for.

use std::{cell::Cell, mem::take, rc::Rc, sync::Arc};

use meow_module_api::{
    ApiVersion, Manifest, Module, ModuleEntry,
    contribute::{Contributions, Setting},
    settings::SettingKind,
    tabs::Timestamp,
};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::fake_engine::FakeEngine;
use crate::{
    Application, Arguments, EngineEvent, Environment, EventHandler, Folders, KeyPress, Launch,
    Platform, Preparation, ProfileEvent, ProfileId, TabEvent, TabId, WindowEvent, WindowId,
    WindowState, add_ons::testing::TestRunner, apps::TestEntries, default_browser::TestBrowser,
    file_opener::NoFiles, modules::NoClipboard, programs::TestPrograms, secrets::TestSecrets,
};

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(1_000_000_000) };
}

/// Lets this many milliseconds pass.
pub(super) fn wait(milliseconds: u64) {
    NOW.set(NOW.get() + milliseconds);
}

/// What an earlier Meow hands over.
pub(super) const PASSWORD: &str = "correct horse";

/// The place of a button, as the interface describes it.
pub(super) fn anchor() -> Value {
    json!({"button": {"x": 0.0, "y": 0.0, "width": 9.0, "height": 9.0}, "pressedAt": null})
}

pub(super) fn combination(keys: &str) -> KeyPress {
    KeyPress::parse(keys, Platform::Linux).unwrap()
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
            clock: || Timestamp(NOW.get()),
            secrets: &TestSecrets,
            file_opener: &NoFiles,
            programs: &TestPrograms,
            default_browser: &TestBrowser,
            app_entries: &TestEntries,
            other_browsers: super::import::places,
        };
        let arguments = arguments.iter().map(|argument| (*argument).to_owned());
        let mut launch = Launch::from_arguments(Arguments(arguments.collect()));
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

    pub(super) fn press(&mut self, keys: &str) {
        self.press_in(1, keys);
    }

    /// Presses a combination such as `Mod+Shift+T`.
    pub(super) fn press_in(&mut self, window: u32, keys: &str) {
        let event = WindowEvent::Shortcut {
            key: combination(keys),
            is_repeated: false,
        };
        self.window(window, event);
    }

    /// The user clicks on another window.
    pub(super) fn focus(&mut self, window: u32) {
        let state = WindowState {
            maximized: false,
            focused: true,
            hidden_edge: 0,
        };
        self.window(window, WindowEvent::Changed(state));
    }

    pub(super) fn profile(&mut self, profile: ProfileId, event: ProfileEvent) {
        self.browser.handle(EngineEvent::Profile { profile, event });
    }

    /// Until the history of the first profile has answered.
    pub(super) fn wait_for_history(&mut self) {
        let profile = self.browser.profiles.first_mut().unwrap();
        profile.wait_for_history();
    }

    /// Until another thread has read something for the first profile.
    pub(super) fn wait_for_import(&mut self) {
        let profile = self.browser.profiles.first_mut().unwrap();
        profile.wait_for_import();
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
