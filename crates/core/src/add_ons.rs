//! Add-ons for Meow itself, which the user installs from files.
//!
//! A chosen file is read once and checked. The user sees what it contains and wants, and what they agree to
//! is stored from memory, so that it cannot change meanwhile. From then on the add-on is a module like the
//! built-in ones.

mod candidate;
mod offer;
mod store;

use std::{fmt::Debug, io, sync::Arc};

use meow_module_api::{Manifest, Module, ModuleEntry, pages::Resource};
use tracing::warn;

pub(crate) use self::{
    candidate::read,
    offer::{describe_access, describe_offer},
    store::{AddOnStore, StoredAddOnFile, load},
};

/// Reads the component of an add-on.
pub type ReadComponent = Box<dyn FnOnce() -> io::Result<Vec<u8>> + Send>;

/// Why the code of an add-on cannot run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddOnFault {
    #[error("this computer cannot run add-ons")]
    Unavailable,
    #[error("the code is damaged")]
    Invalid,
    #[error("the code needs functions that this Meow does not have")]
    Incompatible,
}

/// Runs the code of add-ons. What it needs for that is only loaded with the first use.
pub trait AddOnRunner: Debug + Sync {
    /// Whether the code can run, without running it. Takes a while.
    fn check(&self, component: &[u8]) -> Result<(), AddOnFault>;
    /// Creates the module at once. It reads and prepares its code when it starts.
    fn create(&self, component: ReadComponent) -> Box<dyn Module>;
}

/// Where a module comes from.
#[derive(Clone)]
pub(crate) enum ModuleSource {
    BuiltIn(ModuleEntry),
    AddOn {
        file: Arc<StoredAddOnFile>,
        runner: &'static dyn AddOnRunner,
    },
}

impl ModuleSource {
    pub(crate) const fn is_add_on(&self) -> bool {
        matches!(self, Self::AddOn { .. })
    }

    /// Creates the module without starting it.
    pub(crate) fn create(&self) -> Box<dyn Module> {
        match self {
            Self::BuiltIn(entry) => entry.create(),
            Self::AddOn { file, runner } => {
                let file = file.clone();
                runner.create(Box::new(move || file.read()))
            }
        }
    }

    /// The module's file with this path.
    pub(crate) fn file(&self, path: &str) -> Option<Resource> {
        match self {
            Self::BuiltIn(entry) => entry.file(path),
            Self::AddOn { file, .. } => match file.open() {
                Ok(add_on) => add_on.file(path),
                Err(cause) => {
                    warn!(%cause, "cannot read a file of an add-on");
                    None
                }
            },
        }
    }
}

/// An add-on in the profile.
pub(crate) struct StoredAddOn {
    pub(crate) manifest: Manifest,
    pub(crate) file: StoredAddOnFile,
    /// Whether only its name is known, because the file is damaged.
    pub(crate) is_damaged: bool,
}

#[cfg(test)]
pub(crate) mod testing;
