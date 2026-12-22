use std::{cell::RefCell, rc::Rc, sync::Arc};

use meow_module_api::{
    ApiVersion, Manifest, Module, ModuleEntry,
    contribute::{Contributions, Setting},
    network::{FetchId, FetchRequest},
    settings::SettingKind,
};
use meow_ui_protocol::{ExtensionId, Rect};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use crate::{Environment, Key, KeyPress, PageCommand, Settings, WebHooks};

/// Records what the browser asks for.
#[derive(Default)]
struct Log {
    calls: Vec<String>,
    messages: Vec<Value>,
    next_id: u32,
}

#[derive(Clone, Default)]
struct FakeEngine(Rc<RefCell<Log>>);

impl FakeEngine {
    fn log(&self, call: String) {
        self.0.borrow_mut().calls.push(call);
    }
}

impl Engine for FakeEngine {
    fn open_tab(&self, address: &str) -> TabId {
        self.log(format!("open {address}"));
        let mut log = self.0.borrow_mut();
        log.next_id += 1;
        TabId(log.next_id)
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
    fn stop(&self, tab: TabId) {
        self.log(format!("stop {}", tab.0));
    }
    fn show_window(&self) {
        self.log("show window".to_owned());
    }
    fn minimize_window(&self) {
        self.log("minimize".to_owned());
    }
    fn toggle_maximize_window(&self) {
        self.log("maximize".to_owned());
    }
    fn close_window(&self) {
        self.log("close window".to_owned());
    }
    fn set_page_insets(&self, insets: Insets) {
        self.log(format!("top {}", insets.top));
    }
    fn set_dark(&self, _dark: bool) {}
    fn set_privacy(&self, privacy: &Privacy) {
        self.log(format!("cookies {}", privacy.block_third_party_cookies));
    }
    fn focus_interface(&self) {
        self.log("focus interface".to_owned());
    }
    fn send_to_interface(&self, message: &str) {
        let message = serde_json::from_str(message).unwrap();
        self.0.borrow_mut().messages.push(message);
    }
    fn open_extension_popup(&self, extension: &ExtensionId, _anchor: Rect) {
        self.log(format!("popup {}", extension.0));
    }
    fn waker(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
    fn set_web_hooks(&self, _hooks: Arc<WebHooks>) {}
    fn update_isolated_scripts(&self) {}
    fn run_in_page(&self, tab: TabId, module: &str, _command: PageCommand) {
        self.log(format!("run in {} for {module}", tab.0));
    }
    fn fetch(&self, _id: FetchId, request: FetchRequest) {
        self.log(format!("fetch {}", request.url));
    }
    fn cancel_fetch(&self, _id: FetchId) {}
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

struct Fixture {
    browser: Browser<FakeEngine>,
    engine: FakeEngine,
    /// Comes last, because the browser saves its settings when it is dropped.
    _folder: TempDir,
}

impl Fixture {
    /// A visible window with one tab.
    fn new() -> Self {
        let mut fixture = Self::hidden();
        fixture.send(&json!({"type": "resized", "height": 80}));
        fixture.take();
        fixture
    }

    fn hidden() -> Self {
        let engine = FakeEngine::default();
        // Tests run at the same time and must not see each other's settings.
        let folder = tempfile::tempdir().unwrap();
        let settings = SettingsStore::open(folder.path().join("settings.json"));
        let environment = Environment {
            folder: folder.path().join("modules"),
            platform: Platform::Linux,
            language: "en-US".to_owned(),
            version: "0.0.0",
        };
        let modules = Modules::start(&[Silent::ENTRY], &environment, &Settings::default());
        let browser = Browser::start(engine.clone(), settings, modules, Platform::Linux, &[]);
        Self {
            browser,
            engine,
            _folder: folder,
        }
    }

    fn send(&mut self, command: &Value) {
        let message = command.to_string();
        self.browser.handle(EngineEvent::InterfaceMessage(message));
    }

    fn press(&mut self, key: Key) {
        self.browser.handle(EngineEvent::Shortcut(KeyPress {
            key,
            command: true,
            shift: false,
            alt: false,
        }));
    }

    /// Everything the browser did since the last call.
    fn take(&self) -> (Vec<String>, Vec<Value>) {
        let mut log = self.engine.0.borrow_mut();
        (
            std::mem::take(&mut log.calls),
            std::mem::take(&mut log.messages),
        )
    }

    fn calls(&self) -> Vec<String> {
        self.take().0
    }
}

#[test]
fn the_window_appears_when_the_interface_is_drawn() {
    let mut fixture = Fixture::hidden();
    assert_eq!(fixture.calls(), ["cookies true", "open about:blank"]);
    fixture.send(&json!({"type": "ready"}));
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    assert_eq!(messages[0]["type"], "snapshot");
    assert_eq!(messages[0]["state"]["activeTab"], 1);

    fixture.send(&json!({"type": "resized", "height": 80}));
    assert_eq!(
        fixture.calls(),
        ["top 80", "show window", "show 1", "focus interface"]
    );
    fixture.send(&json!({"type": "resized", "height": 60}));
    assert_eq!(fixture.calls(), ["top 60"]);
}

#[test]
fn typing_an_address_loads_it_in_that_tab() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "navigate", "id": 1, "input": "example.org"}));
    assert_eq!(fixture.calls(), ["navigate 1 http://example.org"]);
}

#[test]
fn changed_privacy_reaches_the_engine_and_the_interface() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({
        "type": "setPrivacy",
        "privacy": {"blockThirdPartyCookies": false, "https": "off"},
    }));
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["cookies false"]);
    assert_eq!(messages[0]["type"], "privacyChanged");
    assert_eq!(messages[0]["privacy"]["hideLocalAddresses"], true);

    fixture.send(&json!({"type": "navigate", "id": 1, "input": "example.org"}));
    assert_eq!(fixture.calls(), ["navigate 1 https://example.org"]);
}

#[test]
fn a_tab_closes_only_after_its_page_agreed() {
    let mut fixture = Fixture::new();
    fixture.press(Key::Character('T'));
    fixture.take();
    fixture.press(Key::Character('W'));
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["close 2"]);
    assert!(messages.is_empty());

    fixture.browser.handle(EngineEvent::TabClosed(TabId(2)));
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["show 1"]);
    assert_eq!(messages[0], json!({"type": "tabClosed", "id": 2}));
    assert_eq!(messages[1], json!({"type": "tabActivated", "id": 1}));
}

#[test]
fn closing_the_last_tab_closes_the_window() {
    let mut fixture = Fixture::new();
    fixture.browser.handle(EngineEvent::TabClosed(TabId(1)));
    assert_eq!(fixture.calls(), ["close window"]);
}

#[test]
fn the_window_can_outlive_its_last_tab() {
    let mut fixture = Fixture::new();
    fixture
        .browser
        .settings
        .update(|settings| settings.close_window_with_last_tab = false);
    fixture.browser.handle(EngineEvent::TabClosed(TabId(1)));
    assert_eq!(
        fixture.calls(),
        ["open about:blank", "show 2", "focus interface"]
    );
    fixture.send(&json!({"type": "closeWindow"}));
    fixture.browser.handle(EngineEvent::TabClosed(TabId(2)));
    assert_eq!(fixture.calls(), ["close window", "close window"]);
}

#[test]
fn a_tab_opened_by_a_page_in_the_background_stays_there() {
    let mut fixture = Fixture::new();
    let tab = NewTab {
        id: TabId(7),
        opener: TabId(1),
        foreground: false,
    };
    fixture.browser.handle(EngineEvent::TabOpened(tab));
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    assert_eq!(messages[0]["index"], 1);
    assert_eq!(messages.len(), 1);
}

#[test]
fn every_move_is_answered_with_the_place_of_the_tab() {
    let mut fixture = Fixture::new();
    fixture.press(Key::Character('T'));
    fixture.press(Key::Character('T'));
    fixture.take();
    let mut answer = |before: Option<u32>| {
        fixture.send(&json!({"type": "moveTab", "id": 3, "before": before}));
        fixture.take()
    };
    let moved = |index: u32| vec![json!({"type": "tabMoved", "id": 3, "index": index})];
    assert_eq!(answer(Some(1)), (vec![], moved(0)));
    assert_eq!(answer(None), (vec![], moved(2)));
    // The neighbour may have closed while the message was on its way.
    assert_eq!(answer(Some(9)), (vec![], moved(2)));
}

#[test]
fn an_extension_opens_a_real_tab() {
    let mut fixture = Fixture::new();
    fixture.browser.handle(EngineEvent::TabRequested {
        address: "https://example.org".to_owned(),
        foreground: true,
    });
    assert_eq!(fixture.calls(), ["open https://example.org", "show 2"]);
}

#[test]
fn only_real_changes_reach_the_interface() {
    let mut fixture = Fixture::new();
    let title = || EngineEvent::TabChanged {
        tab: TabId(1),
        change: TabChange::Address("https://example.org/".to_owned()),
    };
    fixture.browser.handle(title());
    fixture.browser.handle(title());
    let (_, messages) = fixture.take();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["tab"]["url"], "https://example.org/");
}

#[test]
fn settings_open_once() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "openSettings"}));
    assert_eq!(fixture.calls(), ["open meow://settings/", "show 2"]);
    fixture.browser.handle(EngineEvent::TabChanged {
        tab: TabId(2),
        change: TabChange::Address(format!("{SETTINGS_PAGE}#privacy")),
    });
    fixture.send(&json!({"type": "openSettings"}));
    assert_eq!(fixture.calls(), ["show 2"]);
}

#[test]
fn the_icon_stays_within_a_site_only() {
    let mut fixture = Fixture::new();
    let mut icon_after = |change| {
        let tab = TabId(1);
        let change = EngineEvent::TabChanged { tab, change };
        fixture.browser.handle(change);
        fixture.take().1[0]["tab"]["icon"].clone()
    };
    icon_after(TabChange::Address("https://example.org/".to_owned()));
    icon_after(TabChange::Icon(Some("data:icon".to_owned())));
    let same_site = icon_after(TabChange::Address("https://example.org/other".to_owned()));
    assert_eq!(same_site, "data:icon");
    let other_site = icon_after(TabChange::Address("https://example.com/".to_owned()));
    assert!(other_site.is_null());
}

#[test]
fn an_unknown_message_is_ignored() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "selfDestruct"}));
    assert!(fixture.calls().is_empty());
}

#[test]
fn events_do_not_reveal_addresses_in_logs() {
    let event = EngineEvent::TabRequested {
        address: "https://secret.example".to_owned(),
        foreground: true,
    };
    assert_eq!(format!("{event:?}"), "TabRequested");
}

#[test]
fn module_settings_are_shown_translated_and_changed() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({
        "type": "setModuleSetting", "module": "silent", "key": "loud", "value": false,
    }));
    let shown = |fixture: &Fixture| {
        let messages = fixture.take().1;
        let last = messages.last().unwrap();
        assert_eq!(last["type"], "modulesChanged");
        last["modules"][0]["settings"][0].clone()
    };
    let setting = shown(&fixture);
    assert_eq!(setting["title"], "Loud");
    assert_eq!(
        (&setting["value"], &setting["default"]),
        (&json!(false), &json!(true))
    );
    let stored = &fixture.browser.settings.get().modules["silent"];
    assert_eq!(stored["loud"], false.into());

    let mut appearance = serde_json::to_value(Appearance::default()).unwrap();
    appearance["language"] = "de".into();
    fixture.send(&json!({"type": "setAppearance", "appearance": appearance}));
    assert_eq!(shown(&fixture)["title"], "Laut");

    fixture.send(&json!({"type": "resetModuleSettings", "module": "silent"}));
    assert_eq!(shown(&fixture)["value"], true);
    assert!(fixture.browser.settings.get().modules.is_empty());
}
