//! The thread of a module.

use std::{
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    time::Instant,
};

use meow_module_api::{
    Event, Grants, ModuleEntry, Result, StopReason,
    host::{Failure, ModuleRunner},
};
use tracing::error;

use super::{host::ModuleHost, mailbox::Task};

/// What reaches a module.
pub(crate) enum Message {
    Start,
    Event(Event),
    TimersChanged,
    Stop(StopReason),
}

/// A module and what belongs to it on its own thread.
pub(crate) struct Worker {
    pub(crate) entry: ModuleEntry,
    pub(crate) host: Arc<ModuleHost>,
    pub(crate) inbox: Receiver<Message>,
    /// Is dropped as soon as the module has started or failed to.
    pub(crate) starting: Sender<()>,
}

impl Worker {
    /// Runs the module from the first [`Message::Start`] until it ends or fails.
    pub(crate) fn run(self) {
        let Self {
            entry,
            host,
            inbox,
            starting,
        } = self;
        loop {
            match inbox.recv() {
                Ok(Message::Start) => break,
                Ok(Message::Stop(_)) | Err(_) => return,
                // They already concern the state that the module finds when it starts.
                Ok(Message::Event(_) | Message::TimersChanged) => {}
            }
        }
        let runner = start(entry, &host);
        drop(starting);
        let ended = runner.and_then(|runner| handle_events(runner, &host, &inbox));
        if let Err(failure) = ended {
            error!(module = %host.module, %failure, "the module has ended");
            let _ = host.change_hooks(super::web_hooks::Hooks::clear);
            host.shared
                .mailbox
                .post(Task::ModuleEnded { module: host.index });
        }
    }
}

fn start(entry: ModuleEntry, host: &Arc<ModuleHost>) -> Result<ModuleRunner, Failure> {
    let manifest = entry.manifest();
    let version = manifest.version.clone();
    let reason = host
        .storage
        .start_reason(&version)
        .map_err(Failure::Error)?;
    // Meow vouches for the modules it contains, so nobody has to be asked.
    let grants = Grants::new(manifest.permissions.iter().copied());
    let runner = ModuleRunner::start(manifest, || entry.create(), host.clone(), grants, &reason)?;
    host.storage
        .confirm_start(&version)
        .map_err(Failure::Error)?;
    Ok(runner)
}

/// Returns once the module stopped, or why it cannot go on.
fn handle_events(
    mut runner: ModuleRunner,
    host: &ModuleHost,
    inbox: &Receiver<Message>,
) -> Result<(), Failure> {
    loop {
        match receive(host, inbox) {
            Some(Message::Event(event)) => deliver(&mut runner, host, &event)?,
            Some(Message::Start | Message::TimersChanged) => {}
            Some(Message::Stop(reason)) => return runner.stop(reason),
            None => return runner.stop(StopReason::Shutdown),
        }
        for timer in host.timers.take_due(Instant::now()) {
            deliver(&mut runner, host, &Event::TimerFired(timer))?;
        }
    }
}

/// Waits for a message or the next timer. Returns none if the browser is gone.
fn receive(host: &ModuleHost, inbox: &Receiver<Message>) -> Option<Message> {
    let Some(due) = host.timers.next() else {
        return inbox.recv().ok();
    };
    match inbox.recv_timeout(due.saturating_duration_since(Instant::now())) {
        Ok(message) => Some(message),
        Err(RecvTimeoutError::Timeout) => Some(Message::TimersChanged),
        Err(RecvTimeoutError::Disconnected) => None,
    }
}

/// Logs an error of the module. Only what ends the module is returned.
fn deliver(runner: &mut ModuleRunner, host: &ModuleHost, event: &Event) -> Result<(), Failure> {
    match runner.deliver(event) {
        Err(Failure::Error(cause)) => {
            error!(module = %host.module, event = %event.kind(), %cause, "the module failed");
            Ok(())
        }
        result => result,
    }
}
