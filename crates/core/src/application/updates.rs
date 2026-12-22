//! What the user does about new versions of Meow.

use meow_ui_protocol::{Menu, UiCommand, UpdateSettings, UpdateStatus, Updates};

use super::{Application, Shared};
use crate::{
    ProfileId, WindowId,
    engine::{Engine, WindowEvent},
    profile::Profile,
};

impl<E> Shared<E> {
    pub(crate) fn updates(&self) -> Updates {
        Updates {
            version: self.environment.version.to_owned(),
            settings: self.settings.borrow().get().updates.clone(),
            status: self.update_service.borrow().status(),
            closes_guest: self.has_guest.get(),
        }
    }
}

impl<E: Engine> Application<E> {
    /// Called with the first message of the interface.
    pub(super) fn start_updates(&mut self) {
        if self.has_started_updates {
            return;
        }
        self.has_started_updates = true;
        let settings = self.shared.settings.borrow().get().updates.clone();
        let changed = self.shared.engine.application_waker();
        let mut service = self.shared.update_service.borrow_mut();
        service.start(&settings, changed);
    }

    pub(super) fn set_update_settings(&mut self, changed: UpdateSettings) {
        self.shared.update_service.borrow().configure(&changed);
        let mut settings = self.shared.settings.borrow_mut();
        settings.update(|settings| settings.updates = changed);
        drop(settings);
        self.show_updates();
    }

    pub(super) fn show_updates(&self) {
        for profile in &self.profiles {
            profile.show_updates();
        }
    }

    /// Asks before downloads are lost.
    pub(super) fn restart_to_update(&mut self, position: usize, window: WindowId) {
        let mut profiles = self.profiles.iter();
        if !profiles.any(Profile::has_unfinished_downloads) {
            self.close_to_update();
        } else if let Some(profile) = self.profiles.get(position) {
            profile.open_download_menu(window, Menu::RestartWithDownloads);
        }
    }

    pub(super) fn close_to_update(&mut self) {
        let status = self.shared.update_service.borrow().status();
        if !matches!(status, UpdateStatus::Ready { .. }) {
            return;
        }
        self.set_restart(true);
        let open = self.profiles.iter().filter(|open| !open.is_deleted());
        let open: Vec<_> = open.map(Profile::id).collect();
        let mut settings = self.shared.settings.borrow_mut();
        settings.update(|settings| {
            let is_stored = |id: &ProfileId| settings.has_profile(*id);
            let stored = open.into_iter().filter(is_stored);
            settings.reopened_profiles = stored.collect();
        });
        drop(settings);
        for profile in &mut self.profiles {
            profile.close_windows();
        }
    }

    pub(super) fn set_restart(&mut self, restart: bool) {
        if self.is_restarting != restart {
            self.is_restarting = restart;
            self.shared.update_service.borrow().set_restart(restart);
            if !restart {
                let mut settings = self.shared.settings.borrow_mut();
                settings.update(|settings| settings.reopened_profiles.clear());
                drop(settings);
                for profile in &mut self.profiles {
                    profile.abandon_restart();
                }
            }
        }
    }
}

/// Whether the user goes on although a page kept Meow from restarting. When they close it later, it
/// has to stay closed.
pub(super) fn abandons_restart(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::CloseRequested | WindowEvent::Shortcut(_)
    )
}

/// Like [`abandons_restart`] for the interface.
pub(super) fn command_abandons_restart(command: &UiCommand) -> bool {
    matches!(
        command,
        UiCommand::CloseWindow
            | UiCommand::CloseTab { .. }
            | UiCommand::CloseOtherTabs { .. }
            | UiCommand::CloseTabsAfter { .. }
            | UiCommand::DuplicateTab { .. }
            | UiCommand::ReopenTab { .. }
            | UiCommand::NewTab
            | UiCommand::Navigate { .. }
            | UiCommand::OpenSettings { .. }
    )
}
