//! A guest uses a temporary profile. They learn nothing about the stored ones and change nothing that
//! outlives their last window.

use meow_ui_protocol::{MainMenuEntry, UiCommand};

use super::Application;
use crate::{
    Settings,
    engine::Engine,
    launch::RequestedProfile,
    profile::{Profile, addresses},
};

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

    /// Opens what must not leave anything in a stored profile. Whoever asks only wants it to be private,
    /// and this alone decides that a guest window is the place for it. A link joins the open one, and
    /// without a link a new one opens.
    pub(super) fn open_private_page(&mut self, address: String) {
        let mut guests = self.profiles.iter_mut().filter(|open| open.is_temporary());
        if address.is_empty()
            && let Some(guest) = guests.next()
        {
            guest.open_window(Vec::new());
        } else {
            self.open(RequestedProfile::Temporary, addresses(address));
        }
    }

    /// The settings of the profile that was used last, from which the user opens a guest window.
    pub(super) fn last_settings(&self) -> Settings {
        let is_stored = |open: &&Profile<E>| !open.is_temporary() && !open.is_deleted();
        if let Some(open) = self.profiles.iter().find(is_stored) {
            return open.settings().clone();
        }
        let settings = self.shared.settings.borrow();
        self.shared.environment.last_settings(settings.get())
    }
}

/// The entry of the context menu that leads to [`Application::open_private_page`].
pub(super) fn private_link_title(language: &str) -> &'static str {
    if language.split('-').next() == Some("de") {
        "Link im Gastfenster öffnen"
    } else {
        "Open link in guest window"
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
            | UiCommand::BrowsingData { .. }
            | UiCommand::SetUpdateSettings { .. }
            | UiCommand::CheckForUpdate
            | UiCommand::CheckDefaultBrowser
            | UiCommand::BecomeDefaultBrowser
            | UiCommand::InstallUpdate
            | UiCommand::RestartToUpdate
            | UiCommand::CancelDownloadsAndRestart
            | UiCommand::ChooseMainMenuEntry {
                entry: MainMenuEntry::History
                    | MainMenuEntry::Extensions
                    | MainMenuEntry::ClearBrowsingData
            }
    )
}
