//! The part a feature implements.

use std::fmt;

use crate::{context::Context, error::Result, event::Event, manifest::Manifest, pages::Resource};

/// Why a module starts.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StartReason {
    /// For the first time, nothing is stored yet.
    Installed,
    /// For the first time in a new version. The place to convert stored data.
    Updated {
        /// Version of the module that ran before.
        from: String,
    },
    /// Any other start.
    Normal,
}

names! {
    /// Why a module stops.
    pub enum StopReason {
        /// Meow exits.
        Shutdown = "shutdown",
        /// The user disabled it.
        Disabled = "disabled",
        /// A new version replaces it.
        Update = "update",
        /// It was idle. It starts again when it is needed.
        Idle = "idle",
    }
}

/// A feature of Meow.
///
/// # Threads and time
///
/// Meow never calls a module on its user interface thread and never waits for it, so a slow module only
/// delays itself. The methods of one module are never called at the same time. Calls into the browser may
/// block briefly. What takes longer returns an identifier at once and reports its result as an [`Event`].
///
/// # Failure
///
/// An error is logged and the module goes on. A panic, or an error of the kind
/// [`Fatal`](crate::ErrorKind::Fatal), ends the module but not the browser.
///
/// # Example
///
/// ```
/// use meow_module_api::{ApiVersion, Context, Event, Manifest, Module, ModuleEntry, Result};
/// use meow_module_api::contribute::{Command, Contributions};
///
/// #[derive(Default)]
/// struct Counter {
///     presses: u32,
/// }
///
/// impl Module for Counter {
///     fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
///         match event {
///             Event::CommandInvoked(_) => {
///                 self.presses += 1;
///                 context.storage()?.set("presses", &self.presses.to_le_bytes())
///             }
///             _ => Ok(()),
///         }
///     }
/// }
///
/// fn manifest() -> Manifest {
///     let commands = [Command::new("count", "Count")];
///     Manifest::new("counter", "Counter", "1.0.0", ApiVersion::CURRENT)
///         .contributes(Contributions::new().commands(commands))
/// }
///
/// pub const MODULE: ModuleEntry = ModuleEntry::new(manifest, || Box::new(Counter::default()));
/// ```
pub trait Module: Send {
    /// Called once before any event.
    fn start(&mut self, context: &Context, reason: &StartReason) -> Result<()> {
        let _ = (context, reason);
        Ok(())
    }

    /// Called for each event the module asked for or that answers it, in the order they happened.
    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        let _ = (context, event);
        Ok(())
    }

    /// Called once at the end. Time is short: save early and use this only for what is left.
    fn stop(&mut self, context: &Context, reason: StopReason) -> Result<()> {
        let _ = (context, reason);
        Ok(())
    }
}

/// Everything Meow needs to know of a built-in module: how to describe it and how to create it.
///
/// Creating the module must be cheap. The work belongs into [`Module::start`].
#[derive(Clone, Copy)]
pub struct ModuleEntry {
    manifest: fn() -> Manifest,
    create: fn() -> Box<dyn Module>,
    file: fn(&str) -> Option<Resource>,
}

impl ModuleEntry {
    /// Describes a module without own files.
    pub const fn new(manifest: fn() -> Manifest, create: fn() -> Box<dyn Module>) -> Self {
        Self {
            manifest,
            create,
            file: |_| None,
        }
    }

    /// Provides the files that pages, panels and icons in the manifest refer to.
    #[must_use]
    pub const fn with_files(mut self, file: fn(&str) -> Option<Resource>) -> Self {
        self.file = file;
        self
    }

    /// The module's description.
    pub fn manifest(&self) -> Manifest {
        (self.manifest)()
    }

    /// Creates the module without starting it.
    pub fn create(&self) -> Box<dyn Module> {
        (self.create)()
    }

    /// The module's file with this path.
    pub fn file(&self, path: &str) -> Option<Resource> {
        (self.file)(path)
    }
}

impl fmt::Debug for ModuleEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModuleEntry")
            .finish_non_exhaustive()
    }
}
