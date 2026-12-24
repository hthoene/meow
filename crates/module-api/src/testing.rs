//! A simulated browser for tests of modules, without windows, network or files.
//!
//! ```
//! use std::sync::Arc;
//! use meow_module_api::{ApiVersion, Context, Grants, Manifest, Permission, testing::TestHost};
//!
//! let host = Arc::new(TestHost::new());
//! let tab = host.add_tab("https://example.com/");
//! let manifest = Manifest::new("sleeper", "Sleeper", "1.0.0", ApiVersion::CURRENT);
//! let context = Context::new(Arc::new(manifest), Grants::new([Permission::Tabs]), host.clone());
//!
//! context.tabs()?.sleep(tab)?;
//! assert!(context.tabs()?.get(tab)?.asleep);
//! assert_eq!(host.calls(), ["tabs.sleep 1"]);
//! # Ok::<(), meow_module_api::Error>(())
//! ```

mod areas;
mod tabs;

use std::{
    collections::{BTreeMap, HashMap},
    fmt::{self, Display},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use crate::{
    downloads::Downloads,
    error::Result,
    feature,
    host::{Host, HostInfo, LogLevel, Platform},
    navigation::NavigationGuard,
    network::{Http, Network, RequestFilter, Rule},
    notifications::Notifications,
    pages::{DocumentHook, DocumentViewer, PageScript, Pages},
    permission::Permission,
    settings::{SettingValue, Settings},
    storage::Storage,
    system::{Clipboard, Timers},
    tabs::{TabId, TabInfo, Tabs, WindowId, WindowInfo, Windows},
    theme::{Theme, Themes},
    ui::Ui,
    version::ApiVersion,
};

/// A simulated browser.
///
/// Tabs, windows, settings, storage, themes and clipboard behave like the real ones as far as a module can
/// tell. Everything a module triggers is also noted in [`TestHost::calls`]. Events are not sent on their
/// own: a test hands them to the module.
pub struct TestHost {
    info: HostInfo,
    next_id: AtomicU64,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    calls: Vec<String>,
    logs: Vec<(LogLevel, String)>,
    tabs: Vec<TabInfo>,
    windows: Vec<WindowInfo>,
    settings: HashMap<String, SettingValue>,
    storage: BTreeMap<String, Vec<u8>>,
    clipboard: Option<String>,
    themes: Vec<Theme>,
    active_theme: usize,
    scripts: BTreeMap<String, PageScript>,
    rules: BTreeMap<String, Vec<Rule>>,
    filter: Option<Arc<dyn RequestFilter>>,
    navigation_guard: Option<Arc<dyn NavigationGuard>>,
    document_hook: Option<Arc<dyn DocumentHook>>,
    document_viewer: Option<Arc<dyn DocumentViewer>>,
}

impl TestHost {
    /// Creates a browser without tabs that offers every feature.
    pub fn new() -> Self {
        let features = [
            feature::NETWORK_RULES,
            feature::REQUEST_FILTER,
            feature::DOCUMENT_HOOK,
            feature::DOCUMENT_VIEWER,
            feature::NAVIGATION_GUARD,
            feature::SYSTEM_NOTIFICATIONS,
        ];
        let info = HostInfo::new(ApiVersion::CURRENT, "0.0.0", Platform::Linux)
            .locale("en-US")
            .features(features.map(str::to_owned));
        Self::with_info(info)
    }

    /// Creates a browser with other properties.
    pub fn with_info(info: HostInfo) -> Self {
        let state = State {
            themes: vec![Theme::new("dark", "Dark")],
            ..State::default()
        };
        Self {
            info,
            next_id: AtomicU64::new(1),
            state: Mutex::new(state),
        }
    }

    /// What the module triggered so far, one line per call: area, function and arguments.
    pub fn calls(&self) -> Vec<String> {
        self.state().calls.clone()
    }

    /// What the module logged so far.
    pub fn logs(&self) -> Vec<(LogLevel, String)> {
        self.state().logs.clone()
    }

    /// Opens a tab without noting it as a call.
    pub fn add_tab(&self, url: &str) -> TabId {
        let id = TabId::from_raw(self.next_id());
        let tab = TabInfo::new(id, WindowId::from_raw(1)).url(url);
        self.state().tabs.push(tab);
        id
    }

    /// Changes a tab without noting it as a call.
    pub fn update_tab(&self, tab: TabId, change: impl FnOnce(&mut TabInfo)) {
        if let Some(info) = self.state().tabs.iter_mut().find(|info| info.id == tab) {
            change(info);
        }
    }

    /// Gives a setting a value. Without one, the setting does not exist.
    pub fn set_setting(&self, key: &str, value: impl Into<SettingValue>) {
        self.state().settings.insert(key.to_owned(), value.into());
    }

    /// The filter the module set.
    pub fn filter(&self) -> Option<Arc<dyn RequestFilter>> {
        self.state().filter.clone()
    }

    /// The navigation guard the module set.
    pub fn navigation_guard(&self) -> Option<Arc<dyn NavigationGuard>> {
        self.state().navigation_guard.clone()
    }

    /// The rules the module set under this name.
    pub fn rules(&self, set: &str) -> Vec<Rule> {
        self.state().rules.get(set).cloned().unwrap_or_default()
    }

    /// The document hook the module set.
    pub fn document_hook(&self) -> Option<Arc<dyn DocumentHook>> {
        self.state().document_hook.clone()
    }

    /// The document viewer the module set.
    pub fn document_viewer(&self) -> Option<Arc<dyn DocumentViewer>> {
        self.state().document_viewer.clone()
    }

    /// The page script the module added under this name.
    pub fn script(&self, id: &str) -> Option<PageScript> {
        self.state().scripts.get(id).cloned()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    fn note(&self, call: impl Display) {
        self.state().calls.push(call.to_string());
    }
}

impl Default for TestHost {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for TestHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TestHost")
            .field("calls", &self.calls())
            .finish_non_exhaustive()
    }
}

macro_rules! offer {
    ( $( $name:ident: $area:ident, )* ) => {
        $(
            fn $name(&self) -> Result<&dyn $area> {
                Ok(self)
            }
        )*
    };
}

impl Host for TestHost {
    fn info(&self) -> &HostInfo {
        &self.info
    }

    fn log(&self, level: LogLevel, message: &str) {
        self.state().logs.push((level, message.to_owned()));
    }

    fn request_permission(&self, permission: Permission) -> Result<()> {
        self.note(format_args!("request_permission {permission}"));
        Ok(())
    }

    /// Runs the work at once, so that tests need not wait.
    fn spawn(&self, work: Box<dyn FnOnce() + Send>) -> Result<()> {
        work();
        Ok(())
    }

    offer! {
        tabs: Tabs,
        windows: Windows,
        network: Network,
        http: Http,
        pages: Pages,
        ui: Ui,
        settings: Settings,
        storage: Storage,
        timers: Timers,
        downloads: Downloads,
        notifications: Notifications,
        themes: Themes,
        clipboard: Clipboard,
    }
}
