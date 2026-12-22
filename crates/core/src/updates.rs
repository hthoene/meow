//! What the core needs to keep Meow up to date.

use meow_ui_protocol::{UpdateSettings, UpdateStatus};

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
    /// Whether Meow starts again after it has ended.
    fn set_restart(&self, restart: bool);
}
