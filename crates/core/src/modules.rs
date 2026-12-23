//! Runs the modules and connects them with the browser.
//!
//! Every module has a thread of its own, on which it receives events. The UI thread only sends
//! messages there and never waits for an answer. The places where a module is asked directly, pages
//! that open, requests and new documents, are in [`WebHooks`].

mod add_ons;
mod allowance;
mod buttons;
mod download_list;
mod gaps;
mod host;
mod host_downloads;
mod host_tabs;
mod host_ui;
mod mailbox;
mod menus;
mod navigations;
mod options;
mod own_pages;
mod rules;
mod running;
mod shortcuts;
mod storage;
mod surfaces;
mod tab_list;
mod themes;
mod timers;
mod web_hooks;
mod weight;
mod worker;

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant},
};

use meow_files::Files;
use meow_module_api::{
    Event, EventKind, Incompatible, Manifest, ModuleEntry, Permission, StartMode,
    host::HostInfo,
    network::{FetchId, FetchResult},
    pages::{ScriptResult, ScriptRunId},
};
use meow_ui_protocol::{Appearance, ModuleSettings, Platform, SettingsArea};
use tracing::{error, warn};

#[cfg(test)]
pub(crate) use self::tests::NoClipboard;
use self::{
    add_ons::InstalledAddOn,
    gaps::describe_host,
    host::Shared,
    options::ModuleOptions,
    running::{Ending, Running},
    shortcuts::ModuleShortcut,
    web_hooks::matches_any,
    worker::Message,
};
pub(crate) use self::{
    allowance::Allowance,
    buttons::ButtonChoices,
    download_list::to_module as download_to_module,
    host::no_access,
    mailbox::{TabAction, Task},
    navigations::Navigations,
    options::{Values, from_protocol},
    storage::ModuleStorage,
    tab_list::{to_module, window_from_module, window_to_module},
};
pub use self::{
    allowance::Kept,
    own_pages::{OwnFile, OwnPages},
    web_hooks::{Additions, IsolatedScript, WebHooks},
};
use crate::{
    Environment, ProfileFolder, Settings, Sites,
    add_ons::{AddOnRunner, ModuleSource},
};

/// How long the first page waits for modules that have to see every request.
const START_LIMIT: Duration = Duration::from_secs(2);

/// The modules that run in one profile.
pub(crate) struct Modules {
    /// By a number that is never used again, so that late messages do not reach another module. The
    /// numbers are in the order in which the modules started.
    running: BTreeMap<usize, Running>,
    next: usize,
    /// Modules that were asked to stop, by their identifiers.
    ending: HashMap<String, Ending>,
    built_in: &'static [ModuleEntry],
    add_ons: Vec<InstalledAddOn>,
    runner: &'static dyn AddOnRunner,
    info: HostInfo,
    platform: Platform,
    /// Every module gets a folder for its data in this one.
    folder: Files,
    shared: Shared,
    own_pages: Arc<OwnPages>,
    shortcuts: Vec<ModuleShortcut>,
    /// The language of the system.
    language: String,
    /// Which module waits for the result of a request.
    fetches: HashMap<FetchId, usize>,
    script_runs: HashMap<ScriptRunId, usize>,
}

impl Modules {
    /// Starts the modules that have to run before the first page. The others follow with
    /// [`Self::start_others`]. Returns at once, so that the engine can start meanwhile.
    pub(crate) fn start(
        environment: &Environment,
        folder: &ProfileFolder,
        settings: &Settings,
    ) -> Self {
        let shared = Shared::new(environment.clipboard.clone());
        let mut modules = Self {
            running: BTreeMap::new(),
            next: 0,
            ending: HashMap::new(),
            built_in: environment.modules,
            add_ons: Vec::new(),
            runner: environment.add_ons,
            info: describe_host(environment, settings),
            platform: environment.platform,
            folder: folder.modules(),
            own_pages: Arc::new(OwnPages::new(shared.theme.clone())),
            shortcuts: Vec::new(),
            shared,
            language: environment.language.clone(),
            fetches: HashMap::new(),
            script_runs: HashMap::new(),
        };
        modules.set_appearance(&settings.appearance);
        for entry in environment.modules {
            let manifest = entry.manifest();
            if let Err(cause) = modules.check(&manifest) {
                error!(module = manifest.id, %cause, "the module does not fit this Meow");
                continue;
            }
            modules.add(ModuleSource::BuiltIn(*entry), manifest, settings);
        }
        modules.load_add_ons(folder, settings);
        modules.update_surroundings();
        for module in modules.running.values() {
            if module.manifest.start == StartMode::BeforePages {
                module.send(Message::Start);
            }
        }
        modules
    }

    /// Whether a module can run here at all.
    fn check(&self, manifest: &Manifest) -> Result<(), Incompatible> {
        if own_pages::RESERVED.contains(&&*manifest.id) {
            return Err(Incompatible::Invalid("the id is reserved".to_owned()));
        }
        self.info.check(manifest)
    }

    /// Adapts what is made from all modules together. Has to follow every change of their list.
    fn update_surroundings(&mut self) {
        let modules = self.running.iter();
        let manifests = modules.map(|(index, module)| (*index, &module.manifest));
        self.shortcuts = shortcuts::collect(manifests, self.platform);
        let modules = self.running.values();
        let pages = modules.map(|module| (module.source.clone(), module.manifest.clone()));
        self.own_pages.replace(pages.collect());
    }

    /// What the engine has to apply to web pages.
    pub(crate) fn hooks(&self) -> Arc<WebHooks> {
        self.shared.hooks.clone()
    }

    /// What the engine has to show at the addresses of modules.
    pub(crate) fn own_pages(&self) -> Arc<OwnPages> {
        self.own_pages.clone()
    }

    pub(crate) fn tabs(&self) -> &tab_list::TabList {
        &self.shared.tabs
    }

    pub(crate) fn downloads(&self) -> &download_list::DownloadList {
        &self.shared.downloads
    }

    pub(crate) fn connect(&self, wake: Box<dyn Fn() + Send + Sync>) {
        self.shared.mailbox.connect(wake);
    }

    pub(crate) fn take_tasks(&self) -> Vec<Task> {
        self.shared.mailbox.take()
    }

    /// Waits until the modules that have to see every request are ready.
    pub(crate) fn wait_for_start(&self) {
        let end = Instant::now() + START_LIMIT;
        for module in self.running.values() {
            if module.manifest.start == StartMode::BeforePages && !wait(&module.starting, end) {
                warn!(module = module.manifest.id, "pages load without the module");
            }
        }
    }

    pub(crate) fn start_others(&self) {
        for module in self.running.values() {
            if module.manifest.start != StartMode::BeforePages {
                module.send(Message::Start);
            }
        }
    }

    /// Whether any module wants to hear about this.
    pub(crate) fn wants(&self, kind: EventKind) -> bool {
        self.running.values().any(|module| module.wants(kind))
    }

    /// Sends an event to every module that asked for this kind.
    pub(crate) fn publish(&self, event: &Event) {
        let modules = self.running.values();
        for module in modules.filter(|module| module.wants(event.kind())) {
            module.tell(event.clone());
        }
    }

    pub(crate) fn send(&self, module: usize, event: Event) {
        if let Some(module) = self.running.get(&module) {
            module.tell(event);
        }
    }

    pub(crate) fn find(&self, id: &str) -> Option<usize> {
        let mut modules = self.running.iter();
        let found = modules.find(|(_, module)| module.manifest.id == id)?;
        Some(*found.0)
    }

    /// Whether the module may know which page the user sees.
    pub(crate) fn may_know(&self, module: usize, address: &str) -> bool {
        let known = self.running.get(&module);
        let permissions = known.map_or_default(|module| &*module.manifest.permissions);
        permissions.contains(&Permission::Tabs) || self.may_see(module, address)
    }

    /// The websites that a module may work on.
    pub(crate) fn sites(&self, module: usize) -> Sites {
        let module = self.running.get(&module);
        module.map_or_else(Sites::default, |module| module.sites.clone())
    }

    pub(crate) fn may_see(&self, module: usize, address: &str) -> bool {
        let module = self.running.get(&module);
        module.is_some_and(|module| matches_any(&module.manifest.sites, address))
    }

    pub(crate) fn options(&self, module: usize) -> Option<&ModuleOptions> {
        Some(&self.running.get(&module)?.options)
    }

    /// Identifier and stored settings of a module.
    pub(crate) fn stored_values(&self, module: usize) -> Option<(String, Values)> {
        let module = self.running.get(&module)?;
        Some((module.manifest.id.clone(), module.options.changed_values()))
    }

    /// The language of the interface.
    pub(crate) fn language(&self) -> String {
        self.shared.theme.language()
    }

    /// How the interface looks from now on, and in which language it is.
    pub(crate) fn set_appearance(&mut self, appearance: &Appearance) {
        let language = appearance.language.as_deref();
        let language = language.unwrap_or(&self.language);
        let theme = self.shared.theme.replace(appearance, language);
        language.clone_into(&mut self.info.locale);
        for module in self.running.values_mut() {
            module.set_language(language);
        }
        if let Some(theme) = theme {
            self.publish(&Event::ThemeChanged(theme));
        }
    }

    /// The settings of all modules for the interface.
    pub(crate) fn describe(&self, choices: &ButtonChoices) -> Vec<ModuleSettings> {
        let modules = self.running.values().map(|module| {
            let buttons = choices.describe(&module.shown);
            let mut settings = module.options.describe(module.shown.clone(), buttons);
            if module.source.is_add_on() {
                settings.area = SettingsArea::AddOn;
            }
            settings
        });
        modules
            .filter(|module| !module.settings.is_empty() || !module.buttons.is_empty())
            .collect()
    }

    pub(crate) fn expect_fetch(&mut self, id: FetchId, module: usize) {
        self.fetches.insert(id, module);
    }

    pub(crate) fn finish_fetch(&mut self, result: FetchResult) {
        if let Some(module) = self.fetches.remove(&result.id) {
            self.send(module, Event::FetchFinished(result));
        }
    }

    pub(crate) fn expect_script(&mut self, id: ScriptRunId, module: usize) {
        self.script_runs.insert(id, module);
    }

    pub(crate) fn finish_script(&mut self, result: ScriptResult) {
        if let Some(module) = self.script_runs.remove(&result.id) {
            self.send(module, Event::ScriptFinished(result));
        }
    }
}

/// Waits until the other side of the channel is gone. Returns whether that happened in time.
fn wait(channel: &Receiver<()>, end: Instant) -> bool {
    let limit = end.saturating_duration_since(Instant::now());
    channel.recv_timeout(limit) == Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
}

#[cfg(test)]
mod tests;
