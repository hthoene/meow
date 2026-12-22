//! Starts and stops single modules.

use std::{
    collections::HashMap,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use meow_module_api::{
    Error, ErrorKind, Event, EventKind, Grants, Manifest, Permission, StopReason,
    network::FetchResult, pages::ScriptResult, ui::MenuItem,
};
use tracing::{error, warn};

use super::{
    Modules,
    allowance::{Allowance, Kept},
    buttons::CommandStates,
    gaps::report_gaps,
    host::ModuleHost,
    options::ModuleOptions,
    storage::ModuleStorage,
    timers::ModuleTimers,
    wait,
    weight::Weight,
    worker::{Message, Worker},
};
use crate::{Settings, Sites, add_ons::ModuleSource};

/// How long the end of Meow waits for modules that still store something.
const STOP_LIMIT: Duration = Duration::from_secs(2);

pub(super) struct Running {
    pub(super) source: ModuleSource,
    pub(super) manifest: Manifest,
    /// The manifest in the language of the interface.
    pub(super) shown: Manifest,
    pub(super) commands: CommandStates,
    /// Entries that replace those of a command.
    pub(super) menus: HashMap<String, (Vec<MenuItem>, Kept)>,
    /// Whether it broke down.
    pub(super) has_ended: bool,
    pub(super) options: Arc<ModuleOptions>,
    storage: Arc<ModuleStorage>,
    pub(super) sites: Sites,
    grants: Grants,
    allowance: Allowance,
    /// Whether an event was lost because too much was waiting.
    has_missed: AtomicBool,
    stopped: Arc<OnceLock<StopReason>>,
    inbox: Sender<Message>,
    /// Closed once the module has started.
    pub(super) starting: Receiver<()>,
    /// Closed once the thread has ended.
    pub(super) alive: Receiver<()>,
}

/// A module that was asked to stop and may still store something.
pub(super) struct Ending {
    storage: Arc<ModuleStorage>,
    alive: Receiver<()>,
}

impl Ending {
    /// Waits as long as it takes, so not for the UI thread. The time that an add-on gets for a call is
    /// limited.
    pub(super) fn finish(self) {
        // The other side is only ever dropped.
        let _ = self.alive.recv();
        self.storage.close();
    }
}

/// Runs a module on its own thread. The other side of the channel closes when it has ended.
fn run(worker: Worker) -> Receiver<()> {
    let (running, ended) = channel::<()>();
    let id = worker.manifest.id.clone();
    let spawned = thread::Builder::new().name(id.clone()).spawn(move || {
        worker.run();
        drop(running);
    });
    if let Err(cause) = spawned {
        error!(module = id, kind = ?cause.kind(), "cannot start the module");
    }
    ended
}

fn options(manifest: &Manifest, settings: &Settings, allowance: &Allowance) -> ModuleOptions {
    let declared = manifest.contributes.settings.clone();
    let values = settings.modules.get(&manifest.id).cloned();
    ModuleOptions::new(declared, values.unwrap_or_default(), allowance)
}

impl Modules {
    /// Prepares a module, which starts with [`Message::Start`]. Returns its number.
    pub(super) fn add(
        &mut self,
        source: ModuleSource,
        manifest: Manifest,
        settings: &Settings,
    ) -> usize {
        report_gaps(&manifest);
        let index = self.next;
        self.next += 1;
        let module: Arc<str> = manifest.id.as_str().into();
        let sites: Sites = manifest.sites.as_slice().into();
        // Meow vouches for the modules it contains, and the user agreed to those of an add-on.
        let grants = Grants::new(manifest.permissions.iter().copied());
        let stopped = Arc::new(OnceLock::new());
        let allowance = source.allowance();
        let options = Arc::new(options(&manifest, settings, &allowance));
        let folder = self.folder.folder(&manifest.id);
        let storage = Arc::new(ModuleStorage::new(folder, allowance.clone()));
        let (inbox, messages) = channel();
        let (starting, started) = channel();
        self.shared.hooks.add(index, module.clone(), sites.clone());
        let host = ModuleHost {
            info: self.info.clone(),
            index,
            module,
            is_add_on: source.is_add_on(),
            sites: sites.clone(),
            shown: manifest.contributes.clone(),
            options: options.clone(),
            storage: storage.clone(),
            allowance: allowance.clone(),
            timers: ModuleTimers::default(),
            shared: self.shared.clone(),
            inbox: inbox.clone(),
        };
        let worker = Worker {
            source: source.clone(),
            manifest: manifest.clone(),
            previous: self.ending.remove(&manifest.id),
            host: Arc::new(host),
            inbox: messages,
            grants: grants.clone(),
            stopped: stopped.clone(),
            starting,
        };
        let mut module = Running {
            source,
            shown: manifest.clone(),
            commands: CommandStates::default(),
            menus: HashMap::new(),
            has_ended: false,
            manifest,
            options,
            storage,
            sites,
            grants,
            allowance,
            has_missed: AtomicBool::new(false),
            stopped,
            inbox,
            starting: started,
            alive: run(worker),
        };
        module.set_language(&self.language());
        self.running.insert(index, module);
        index
    }

    /// Ends a module and takes back everything it did, except for its data. It may still store something
    /// for a moment, but loses its permissions at once and hears nothing of what was waiting for it.
    pub(super) fn stop(&mut self, index: usize, reason: StopReason) {
        let Some(module) = self.running.remove(&index) else {
            return;
        };
        for permission in Permission::ALL {
            module.grants.revoke(*permission);
        }
        let _ = module.stopped.set(reason);
        module.send(Message::Stop(reason));
        self.shared.hooks.remove(index);
        let ending = Ending {
            storage: module.storage,
            alive: module.alive,
        };
        self.ending.insert(module.manifest.id, ending);
    }

    /// Forgets that a module is ending. Returns its storage, which is still open.
    pub(super) fn abandon(&mut self, id: &str) -> Option<Arc<ModuleStorage>> {
        self.ending.remove(id).map(|ending| ending.storage)
    }
}

/// Gives the modules a moment to store what is left.
impl Drop for Modules {
    fn drop(&mut self) {
        for module in self.running.values() {
            module.send(Message::Stop(StopReason::Shutdown));
        }
        let end = Instant::now() + STOP_LIMIT;
        let running = self.running.values();
        let running = running.map(|module| (&module.manifest.id, &module.alive, &module.storage));
        let ending = self.ending.iter();
        let ending = ending.map(|(id, ending)| (id, &ending.alive, &ending.storage));
        for (module, alive, storage) in ending.chain(running) {
            if !wait(alive, end) {
                warn!(module, "the module did not stop in time");
            }
            storage.close();
        }
    }
}

impl Running {
    /// A module that has ended receives nothing. Its end is already in the log.
    pub(super) fn send(&self, message: Message) {
        let _ = self.inbox.send(message);
    }

    /// An event waits until the module has time for it. If too much waits already, it is lost, but the
    /// module still learns that something it asked for has ended.
    pub(super) fn tell(&self, event: Event) {
        let (event, kept) = match self.allowance.pass(event.weight()) {
            Ok(kept) => (event, kept),
            Err(_) => match without_content(&event) {
                Some(event) => (event, self.allowance.count(0)),
                None => return self.report_missed(),
            },
        };
        self.send(Message::Event(Box::new(event), kept));
    }

    fn report_missed(&self) {
        if !self.has_missed.swap(true, Ordering::Relaxed) {
            warn!(
                module = self.manifest.id,
                "too much waits for the module, so it misses events"
            );
        }
    }

    pub(super) fn wants(&self, kind: EventKind) -> bool {
        self.manifest.events.contains(&kind)
    }

    pub(super) fn set_language(&mut self, language: &str) {
        self.shown = self.manifest.localized(language);
        self.commands.set_language(language);
    }
}

/// The same answer as an error, if the event is one.
fn without_content(event: &Event) -> Option<Event> {
    let cause = Error::new(ErrorKind::LimitExceeded, "the answer is too large");
    match event {
        Event::FetchFinished(result) => Some(Event::FetchFinished(FetchResult::new(
            result.id,
            Err(cause),
        ))),
        Event::ScriptFinished(result) => Some(Event::ScriptFinished(ScriptResult::new(
            result.id,
            Err(cause),
        ))),
        _ => None,
    }
}
