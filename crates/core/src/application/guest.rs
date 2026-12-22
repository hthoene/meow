//! A guest uses a temporary profile. They learn nothing about the stored ones and change nothing that
//! outlives their last window.

use meow_ui_protocol::{Appearance, UiCommand};

use super::Application;
use crate::{engine::Engine, profile::Profile};

impl<E: Engine + 'static> Application<E> {
    pub(super) fn is_guest(&self, position: usize) -> bool {
        let profile = self.profiles.get(position);
        profile.is_some_and(Profile::is_temporary)
    }

    /// Remembers whether a guest window is open, because a restart would end it.
    pub(super) fn notice_guest(&self) {
        let has_guest = self.profiles.iter().any(Profile::is_temporary);
        if self.shared.has_guest.replace(has_guest) != has_guest {
            self.show_updates();
        }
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

/// Whether a command concerns stored profiles or the whole installation, or what guests cannot have.
pub(super) fn is_closed_to_guests(command: &UiCommand) -> bool {
    matches!(
        command,
        UiCommand::SwitchProfile { .. }
            | UiCommand::CreateProfile { .. }
            | UiCommand::ChangeProfile { .. }
            | UiCommand::DeleteProfile { .. }
            | UiCommand::ProtectProfile { .. }
            | UiCommand::ChangePassword { .. }
            | UiCommand::UnprotectProfile { .. }
            | UiCommand::SetProfileOptions { .. }
            | UiCommand::ChooseAddOn
            | UiCommand::AcceptAddOn { .. }
            | UiCommand::DeclineAddOn { .. }
            | UiCommand::SetAddOnEnabled { .. }
            | UiCommand::RestartAddOn { .. }
            | UiCommand::RemoveAddOn { .. }
            | UiCommand::SetUpdateSettings { .. }
            | UiCommand::CheckForUpdate
            | UiCommand::InstallUpdate
            | UiCommand::RestartToUpdate
            | UiCommand::CancelDownloadsAndRestart
    )
}
