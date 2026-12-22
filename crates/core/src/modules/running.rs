//! Starts and stops single modules.

use std::{
    collections::HashMap,
    sync::{
        Arc, OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use meow_module_api::{EventKind, Grants, Manifest, Permission, StopReason, ui::MenuItem};
use tracing::{error, warn};

use super::{
    Modules,
    buttons::CommandStates,
    gaps::report_gaps,
    host::ModuleHost,
    options::ModuleOptions,
    storage::ModuleStorage,
    timers::ModuleTimers,
    wait,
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
    pub(super) menus: HashMap<String, Vec<MenuItem>>,
    /// Whether it broke down.
    pub(super) has_ended: bool,
    pub(super) options: Arc<ModuleOptions>,
    storage: Arc<ModuleStorage>,
    pub(super) sites: Sites,
    grants: Grants,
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
        let values = settings.modules.get(&manifest.id).cloned();
        let options = Arc::new(ModuleOptions::new(
            manifest.contributes.settings.clone(),
            values.unwrap_or_default(),
        ));
        let storage = Arc::new(ModuleStorage::new(self.folder.folder(&manifest.id)));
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

    pub(super) fn wants(&self, kind: EventKind) -> bool {
        self.manifest.events.contains(&kind)
    }

    pub(super) fn set_language(&mut self, language: &str) {
        self.shown = self.manifest.localized(language);
        self.commands.set_language(language);
    }
}
