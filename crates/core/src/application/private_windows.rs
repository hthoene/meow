//! Private windows share a temporary profile. They show nothing of the stored ones and change nothing that
//! outlives the last of them.

use meow_ui_protocol::{BrowserAction, MainMenuEntry, ShortcutCommand, UiCommand};

use super::Application;
use crate::{
    Settings, WindowId, engine::Engine, launch::RequestedProfile, opening::Opening,
    profile::Profile,
};

impl<E: Engine + 'static> Application<E> {
    pub(super) fn is_private(&self, position: usize) -> bool {
        let profile = self.profiles.get(position);
        profile.is_some_and(Profile::is_temporary)
    }

    /// Remembers whether a private window is open, because a restart would end it.
    pub(super) fn notice_private_window(&self) {
        let has_private_window = self.profiles.iter().any(Profile::is_temporary);
        if self.shared.has_private_window.replace(has_private_window) != has_private_window {
            self.show_updates();
        }
    }

    /// Opens what must not leave anything in a stored profile. Whoever asks only wants it to be private,
    /// and this alone decides which window is the place for it. A link joins the open private one, and
    /// without a link a new one opens.
    pub(super) fn open_private_page(&mut self, address: String) {
        let mut private = self.profiles.iter_mut().filter(|open| open.is_temporary());
        if address.is_empty()
            && let Some(profile) = private.next()
        {
            profile.open_window(Vec::new());
        } else {
            self.open(RequestedProfile::Temporary, Opening::address(address));
        }
    }

    /// Private windows have the shortcuts of the profile from which the user opened them.
    pub(super) fn shortcut_command(
        &mut self,
        position: usize,
        window: WindowId,
        command: ShortcutCommand,
    ) {
        let Some(profile) = self.profiles.get_mut(position) else {
            return;
        };
        profile.shortcut_command(window, command);
        let shortcuts = profile.settings().shortcuts.clone();
        for private in self.profiles.iter_mut().filter(|open| open.is_temporary()) {
            private.change_shortcuts(shortcuts.clone());
        }
    }

    /// The settings of the profile that was used last, from which the user opens a private window.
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
        "Link in privatem Fenster öffnen"
    } else {
        "Open link in private window"
    }
}

/// Whether a command concerns stored profiles or the whole installation, or what private windows do not have.
pub(super) fn is_closed_to_private_windows(command: &UiCommand) -> bool {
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
            | UiCommand::Bookmarks { .. }
            | UiCommand::BrowsingData { .. }
            | UiCommand::Apps { .. }
            | UiCommand::Import { .. }
            | UiCommand::Shortcuts { .. }
            | UiCommand::SetUpdateSettings { .. }
            | UiCommand::CheckForUpdate
            | UiCommand::CheckDefaultBrowser
            | UiCommand::BecomeDefaultBrowser
            | UiCommand::InstallUpdate
            | UiCommand::RestartToUpdate
            | UiCommand::CancelDownloadsAndRestart
            | UiCommand::ChooseMainMenuEntry {
                entry: MainMenuEntry::Bookmarks
                    | MainMenuEntry::History
                    | MainMenuEntry::Extensions
                    | MainMenuEntry::ClearBrowsingData
            }
    )
}

/// Whether a shortcut belongs to what private windows do not have. Pages do not get it either.
pub(super) fn is_action_closed_to_private_windows(action: BrowserAction) -> bool {
    matches!(
        action,
        BrowserAction::SaveBookmark | BrowserAction::BookmarkBar | BrowserAction::ClearBrowsingData
    )
}
