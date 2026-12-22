//! Drives one module and keeps its failures away from the browser.

use std::{fmt, sync::Arc};

use crate::{
    context::Context,
    error::{Error, ErrorKind, Result},
    event::{Event, EventKind},
    host::{Host, contain},
    manifest::{Incompatible, Manifest},
    module::{Module, StartReason, StopReason},
    permission::Grants,
};

/// Why a module does not run or did not handle an event.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Failure {
    /// It does not fit this Meow and was not started.
    #[error(transparent)]
    Incompatible(Incompatible),
    /// It reported an error. If that happened while starting, it does not run, otherwise it goes on.
    #[error(transparent)]
    Error(Error),
    /// It panicked or reported [`ErrorKind::Fatal`], and has ended.
    #[error("the module crashed: {0}")]
    Crashed(Error),
    /// It has ended before.
    #[error("the module has ended")]
    Ended,
}

/// A running module.
///
/// It does not create threads. The browser calls it from a thread that may be blocked, and never from its
/// user interface thread.
pub struct ModuleRunner {
    module: Option<Box<dyn Module>>,
    context: Context,
}

impl ModuleRunner {
    /// Checks a module and starts it.
    ///
    /// `grants` are the permissions the user allowed. Keep a clone to change them later.
    pub fn start(
        manifest: Manifest,
        create: impl FnOnce() -> Box<dyn Module>,
        host: Arc<dyn Host>,
        grants: Grants,
        reason: &StartReason,
    ) -> Result<Self, Failure> {
        host.info()
            .check(&manifest)
            .map_err(Failure::Incompatible)?;
        let context = Context::new(Arc::new(manifest), grants, host);
        let module = Some(contain(create).ok_or_else(panicked)?);
        let mut runner = Self { module, context };
        runner.call(|module, context| module.start(context, reason))?;
        Ok(runner)
    }

    /// Whether the module would receive this sort of event at the moment.
    pub fn wants(&self, kind: EventKind) -> bool {
        let manifest = self.context.manifest();
        let subscribed = !kind.needs_subscription() || manifest.events.contains(&kind);
        subscribed
            && kind
                .permission()
                .is_none_or(|needed| self.context.has_permission(needed))
    }

    /// Hands over an event if the module wants it and may see it.
    ///
    /// Whether the user allowed the module in private windows is for the browser to check first, see
    /// [`Event::is_private`]. Without the wish in its manifest a module never receives such events.
    pub fn deliver(&mut self, event: &Event) -> Result<(), Failure> {
        let hidden = event.is_private() && !self.context.manifest().private_windows;
        if hidden || !self.wants(event.kind()) {
            return Ok(());
        }
        self.call(|module, context| module.on_event(context, event))
    }

    /// Stops the module.
    pub fn stop(mut self, reason: StopReason) -> Result<(), Failure> {
        self.call(|module, context| module.stop(context, reason))
    }

    fn call(
        &mut self,
        code: impl FnOnce(&mut dyn Module, &Context) -> Result<()>,
    ) -> Result<(), Failure> {
        let module = self.module.as_deref_mut().ok_or(Failure::Ended)?;
        match contain(|| code(module, &self.context)) {
            Some(Ok(())) => Ok(()),
            Some(Err(error)) if error.kind() != ErrorKind::Fatal => Err(Failure::Error(error)),
            Some(Err(error)) => {
                self.discard();
                Err(Failure::Crashed(error))
            }
            None => {
                self.discard();
                Err(panicked())
            }
        }
    }

    fn discard(&mut self) {
        // Dropping can panic as well, in particular after a first panic.
        let module = self.module.take();
        let _ = contain(|| drop(module));
    }
}

fn panicked() -> Failure {
    Failure::Crashed(Error::new(ErrorKind::Fatal, "it panicked"))
}

impl Drop for ModuleRunner {
    fn drop(&mut self) {
        self.discard();
    }
}

impl fmt::Debug for ModuleRunner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModuleRunner")
            .field("context", &self.context)
            .field("running", &self.module.is_some())
            .finish()
    }
}
