//! Runs the modules and connects them with the browser.
//!
//! Every module has a thread of its own, on which it receives events. The UI thread only sends
//! messages there and never waits for an answer. The places where a module is asked directly, pages
//! that open, requests and new documents, are in [`WebHooks`].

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
mod shortcuts;
mod storage;
mod surfaces;
mod tab_list;
mod themes;
mod timers;
mod web_hooks;
mod worker;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use meow_module_api::{
    Event, EventKind, Manifest, ModuleEntry, Permission, StartMode, StopReason,
    host::HostInfo,
    network::{FetchId, FetchResult},
    pages::{ScriptResult, ScriptRunId},
    ui::MenuItem,
};
use meow_ui_protocol::{Appearance, ModuleSettings};
use tracing::{error, warn};

#[cfg(test)]
pub(crate) use self::tests::NoClipboard;
pub(crate) use self::{
    buttons::ButtonChoices,
    download_list::to_module as download_to_module,
    host::no_access,
    mailbox::{TabAction, Task},
    navigations::Navigations,
    options::{Values, from_protocol},
    tab_list::{to_module, window_from_module, window_to_module},
};
use self::{
    buttons::CommandStates,
    gaps::{describe_host, report_gaps},
    host::{ModuleHost, Shared},
    options::ModuleOptions,
    shortcuts::ModuleShortcut,
    storage::ModuleStorage,
    timers::ModuleTimers,
    web_hooks::matches_any,
    worker::{Message, Worker},
};
pub use self::{
    own_pages::OwnPages,
    web_hooks::{Additions, IsolatedScript, WebHooks},
};
use crate::{Environment, Settings};

/// How long the first page waits for modules that have to see every request.
const START_LIMIT: Duration = Duration::from_secs(2);
/// How long the end of Meow waits for modules that still store something.
const STOP_LIMIT: Duration = Duration::from_secs(2);

/// The modules that run in one profile.
pub(crate) struct Modules {
    running: Vec<Running>,
    shared: Shared,
    own_pages: Arc<OwnPages>,
    shortcuts: Vec<ModuleShortcut>,
    /// The language of the system.
    language: String,
    /// Which module waits for the result of a request.
    fetches: HashMap<FetchId, usize>,
    script_runs: HashMap<ScriptRunId, usize>,
}

struct Running {
    manifest: Manifest,
    /// The manifest in the language of the interface.
    shown: Manifest,
    commands: CommandStates,
    /// Entries that replace those of a command.
    menus: HashMap<String, Vec<MenuItem>>,
    /// Whether it broke down.
    has_ended: bool,
    options: Arc<ModuleOptions>,
    storage: Arc<ModuleStorage>,
    inbox: Sender<Message>,
    /// Closed once the module has started.
    starting: Receiver<()>,
    /// Closed once the thread has ended.
    alive: Receiver<()>,
}

impl Modules {
    /// Starts the modules that have to run before the first page. The others follow with
    /// [`Self::start_others`]. Returns at once, so that the engine can start meanwhile.
    ///
    /// Every module gets a folder for its data in `folder`.
    pub(crate) fn start(environment: &Environment, folder: &Path, settings: &Settings) -> Self {
        let info = describe_host(environment, settings);
        let fitting = environment.modules.iter().filter_map(|entry| {
            let manifest = entry.manifest();
            let is_reserved = own_pages::RESERVED.contains(&&*manifest.id);
            let cause = info.check(&manifest).err();
            if is_reserved || cause.is_some() {
                error!(
                    module = manifest.id,
                    ?cause,
                    "the module does not fit this Meow"
                );
                return None;
            }
            Some((*entry, manifest))
        });
        let fitting: Vec<_> = fitting.collect();
        let shared = Shared::new(environment.clipboard.clone());
        let mut modules = Self {
            running: Vec::new(),
            own_pages: Arc::new(OwnPages::new(fitting.clone(), shared.theme.clone())),
            shortcuts: shortcuts::collect(
                fitting.iter().map(|(_, manifest)| manifest),
                environment.platform,
            ),
            shared,
            language: environment.language.clone(),
            fetches: HashMap::new(),
            script_runs: HashMap::new(),
        };
        for (entry, manifest) in fitting {
            let values = settings.modules.get(&manifest.id).cloned();
            let folder = folder.join(&manifest.id);
            modules.add(entry, manifest, &info, folder, values.unwrap_or_default());
        }
        modules.set_appearance(&settings.appearance);
        for module in &modules.running {
            if module.manifest.start == StartMode::BeforePages {
                module.send(Message::Start);
            }
        }
        modules
    }

    fn add(
        &mut self,
        entry: ModuleEntry,
        manifest: Manifest,
        info: &HostInfo,
        folder: PathBuf,
        values: Values,
    ) {
        report_gaps(&manifest);
        let module: Arc<str> = manifest.id.as_str().into();
        let sites: Arc<[_]> = manifest.sites.as_slice().into();
        let options = Arc::new(ModuleOptions::new(
            manifest.contributes.settings.clone(),
            values,
        ));
        let storage = Arc::new(ModuleStorage::new(folder));
        let (inbox, messages) = channel();
        let (starting, started) = channel();
        let (running, ended) = channel::<()>();
        self.shared.hooks.add(module.clone(), sites.clone());
        let host = ModuleHost {
            info: info.clone(),
            index: self.running.len(),
            module,
            sites,
            shown: manifest.contributes.clone(),
            options: options.clone(),
            storage: storage.clone(),
            timers: ModuleTimers::default(),
            shared: self.shared.clone(),
            inbox: inbox.clone(),
        };
        let worker = Worker {
            entry,
            host: Arc::new(host),
            inbox: messages,
            starting,
        };
        let thread = thread::Builder::new().name(manifest.id.clone());
        let spawned = thread.spawn(move || {
            worker.run();
            drop(running);
        });
        if let Err(cause) = spawned {
            error!(module = manifest.id, kind = ?cause.kind(), "cannot start the module");
        }
        self.running.push(Running {
            shown: manifest.clone(),
            commands: CommandStates::default(),
            menus: HashMap::new(),
            has_ended: false,
            manifest,
            options,
            storage,
            inbox,
            starting: started,
            alive: ended,
        });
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
        for module in &self.running {
            if module.manifest.start == StartMode::BeforePages && !wait(&module.starting, end) {
                warn!(module = module.manifest.id, "pages load without the module");
            }
        }
    }

    pub(crate) fn start_others(&self) {
        for module in &self.running {
            if module.manifest.start != StartMode::BeforePages {
                module.send(Message::Start);
            }
        }
    }

    /// Whether any module wants to hear about this.
    pub(crate) fn wants(&self, kind: EventKind) -> bool {
        self.running.iter().any(|module| module.wants(kind))
    }

    /// Sends an event to every module that asked for this kind.
    pub(crate) fn publish(&self, event: &Event) {
        for module in self
            .running
            .iter()
            .filter(|module| module.wants(event.kind()))
        {
            module.send(Message::Event(event.clone()));
        }
    }

    pub(crate) fn send(&self, module: usize, event: Event) {
        if let Some(module) = self.running.get(module) {
            module.send(Message::Event(event));
        }
    }

    pub(crate) fn find(&self, id: &str) -> Option<usize> {
        let mut modules = self.running.iter();
        modules.position(|module| module.manifest.id == id)
    }

    /// Whether the module may know which page the user sees.
    pub(crate) fn may_know(&self, module: usize, address: &str) -> bool {
        let known = self.running.get(module);
        let permissions = known.map_or_default(|module| &*module.manifest.permissions);
        permissions.contains(&Permission::Tabs) || self.may_see(module, address)
    }

    pub(crate) fn may_see(&self, module: usize, address: &str) -> bool {
        let module = self.running.get(module);
        module.is_some_and(|module| matches_any(&module.manifest.sites, address))
    }

    pub(crate) fn options(&self, module: usize) -> Option<&ModuleOptions> {
        Some(&self.running.get(module)?.options)
    }

    /// Identifier and stored settings of a module.
    pub(crate) fn stored_values(&self, module: usize) -> Option<(String, Values)> {
        let module = self.running.get(module)?;
        Some((module.manifest.id.clone(), module.options.changed_values()))
    }

    /// How the interface looks from now on, and in which language it is.
    pub(crate) fn set_appearance(&mut self, appearance: &Appearance) {
        let language = appearance.language.as_deref();
        let language = language.unwrap_or(&self.language);
        let theme = self.shared.theme.replace(appearance, language);
        for module in &mut self.running {
            module.shown = module.manifest.localized(language);
            module.commands.set_language(language);
        }
        if let Some(theme) = theme {
            self.publish(&Event::ThemeChanged(theme));
        }
    }

    /// The settings of all modules for the interface.
    pub(crate) fn describe(&self, choices: &ButtonChoices) -> Vec<ModuleSettings> {
        let modules = self.running.iter().map(|module| {
            let buttons = choices.describe(&module.shown);
            module.options.describe(module.shown.clone(), buttons)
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

/// Gives the modules a moment to store what is left.
impl Drop for Modules {
    fn drop(&mut self) {
        for module in &self.running {
            module.send(Message::Stop(StopReason::Shutdown));
        }
        let end = Instant::now() + STOP_LIMIT;
        for module in &self.running {
            if !wait(&module.alive, end) {
                warn!(
                    module = module.manifest.id,
                    "the module did not stop in time"
                );
            }
            module.storage.close();
        }
    }
}

impl Running {
    /// A module that has ended receives nothing. Its end is already in the log.
    fn send(&self, message: Message) {
        let _ = self.inbox.send(message);
    }

    fn wants(&self, kind: EventKind) -> bool {
        self.manifest.events.contains(&kind)
    }
}

/// Waits until the other side of the channel is gone. Returns whether that happened in time.
fn wait(channel: &Receiver<()>, end: Instant) -> bool {
    let limit = end.saturating_duration_since(Instant::now());
    channel.recv_timeout(limit) == Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
}

#[cfg(test)]
mod tests;
