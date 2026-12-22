//! What the core needs to keep Meow up to date.

use meow_ui_protocol::{UpdateSettings, UpdateStatus};

use crate::Protection;

/// Installs new versions next to the running one. All methods return at once.
pub trait UpdateService {
    /// The interface works, so this version does. Looks for updates from now on. Another thread calls
    /// `changed` whenever the status is a different one.
    fn start(&mut self, settings: &UpdateSettings, changed: Box<dyn Fn() + Send + Sync>);
    fn status(&self) -> UpdateStatus;
    /// Applies to what is already going on.
    fn configure(&self, settings: &UpdateSettings);
    fn check(&self);
    /// Downloads the newest version, whatever the settings say.
    fn install(&self);
    /// Why Meow starts again after it has ended, or none if it does not.
    fn set_restart(&self, reason: Option<RestartReason>);
}

#[derive(Debug)]
pub enum RestartReason {
    Update,
    /// The next Meow gives a profile a password.
    Protection(Protection),
}
