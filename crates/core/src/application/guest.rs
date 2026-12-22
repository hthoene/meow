//! A guest uses a temporary profile. They learn nothing about the stored ones and change nothing that
//! outlives their last window.

use meow_ui_protocol::{Appearance, UiCommand};

use super::Application;
use crate::{engine::Engine, profile::Profile};

impl<E: Engine> Application<E> {
    pub(super) fn is_guest(&self, position: usize) -> bool {
        let profile = self.profiles.get(position);
        profile.is_some_and(Profile::is_temporary)
    }

    /// The appearance of the profile that was used last, from which the user opens a guest window.
    pub(super) fn last_appearance(&self) -> Appearance {
        let is_stored = |open: &&Profile<E>| !open.is_temporary() && !open.is_deleted();
        if let Some(open) = self.profiles.iter().find(is_stored) {
            return open.appearance().clone();
        }
        let settings = self.shared.settings.borrow();
        let last = self.shared.environment.last_settings(settings.get());
        last.appearance
    }
}

/// Whether a command concerns stored profiles or the whole installation.
pub(super) fn is_closed_to_guests(command: &UiCommand) -> bool {
    matches!(
        command,
        UiCommand::SwitchProfile { .. }
            | UiCommand::CreateProfile { .. }
            | UiCommand::ChangeProfile { .. }
            | UiCommand::DeleteProfile { .. }
            | UiCommand::SetProfileOptions { .. }
            | UiCommand::SetUpdateSettings { .. }
            | UiCommand::CheckForUpdate
            | UiCommand::InstallUpdate
            | UiCommand::RestartToUpdate
    )
}
