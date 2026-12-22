//! The thread of a module.

use std::{
    sync::{
        Arc, OnceLock,
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    time::Instant,
};

use meow_module_api::{
    Event, Grants, Manifest, Result, StopReason,
    host::{Failure, ModuleRunner},
};
use tracing::{error, warn};

use super::{allowance::Kept, host::ModuleHost, mailbox::Task, running::Ending};
use crate::add_ons::ModuleSource;

/// What reaches a module.
pub(crate) enum Message {
    Start,
    /// With the part of the module's allowance that it takes until the module has dealt with it.
    Event(Box<Event>, Kept),
    TimersChanged,
    Stop(StopReason),
}

/// A module and what belongs to it on its own thread.
pub(crate) struct Worker {
    pub(crate) source: ModuleSource,
    pub(crate) manifest: Manifest,
    /// The same module, if it is still stopping. Two of them must not use the same data.
    pub(crate) previous: Option<Ending>,
    pub(crate) host: Arc<ModuleHost>,
    pub(crate) inbox: Receiver<Message>,
    pub(crate) grants: Grants,
    /// Set as soon as the module has to stop, however much is still waiting for it.
    pub(crate) stopped: Arc<OnceLock<StopReason>>,
    /// Is dropped as soon as the module has started or failed to.
    pub(crate) starting: Sender<()>,
}

impl Worker {
    /// Runs the module from the first [`Message::Start`] until it ends or fails.
    pub(crate) fn run(self) {
        let Self {
            source,
            manifest,
            previous,
            host,
            inbox,
            grants,
            stopped,
            starting,
        } = self;
        loop {
            match inbox.recv() {
                Ok(Message::Start) => break,
                Ok(Message::Stop(_)) | Err(_) => return,
                // They already concern the state that the module finds when it starts.
                Ok(Message::Event(..) | Message::TimersChanged) => {}
            }
        }
        if let Some(previous) = previous {
            previous.finish();
        }
        let runner = start(&source, manifest, &host, grants);
        drop(starting);
        let ended = runner.and_then(|runner| handle_events(runner, &host, &inbox, &stopped));
        if let Err(failure) = ended {
            if host.is_add_on {
                let cause = describe(&failure);
                error!(module = %host.module, cause, "the add-on has ended");
            } else {
                error!(module = %host.module, %failure, "the module has ended");
            }
            let _ = host.change_hooks(super::web_hooks::Hooks::clear);
            host.post_kept(Task::ModuleEnded { module: host.index });
        }
    }
}

/// Without the text of an add-on, which may contain anything.
fn describe(failure: &Failure) -> &'static str {
    match failure {
        Failure::Incompatible(_) => "it does not fit this Meow",
        Failure::Error(_) => "it could not start",
        _ => "it crashed",
    }
}

fn start(
    source: &ModuleSource,
    manifest: Manifest,
    host: &Arc<ModuleHost>,
    grants: Grants,
) -> Result<ModuleRunner, Failure> {
    let version = manifest.version.clone();
    let reason = host
        .storage
        .start_reason(&version)
        .map_err(Failure::Error)?;
    let runner = ModuleRunner::start(manifest, || source.create(), host.clone(), grants, &reason)?;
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
    stopped: &OnceLock<StopReason>,
) -> Result<(), Failure> {
    loop {
        let message = receive(host, inbox);
        host.timers.hear();
        if let Some(reason) = stopped.get() {
            return runner.stop(*reason);
        }
        match message {
            Some(Message::Event(event, _kept)) => deliver(&mut runner, host, &event)?,
            Some(Message::Start | Message::TimersChanged) => {}
            Some(Message::Stop(reason)) => return runner.stop(reason),
            None => return runner.stop(StopReason::Shutdown),
        }
        for timer in host.timers.take_due(Instant::now()) {
            if stopped.get().is_some() {
                break;
            }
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
            let (module, event) = (&*host.module, event.kind());
            if host.is_add_on {
                warn!(module, %event, kind = ?cause.kind(), "the add-on failed");
            } else {
                error!(module, %event, %cause, "the module failed");
            }
            Ok(())
        }
        result => result,
    }
}
