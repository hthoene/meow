//! What the user does about new versions of Meow.

use meow_ui_protocol::{Menu, UiCommand, UpdateSettings, UpdateStatus, Updates};

use super::{Application, Shared, chooser::Chooser};
use crate::{
    ProfileId, RestartReason, WindowId,
    engine::{Engine, WindowEvent},
    profile::Profile,
};

impl<E> Shared<E> {
    pub(crate) fn updates(&self) -> Updates {
        Updates {
            version: self.environment.version.to_owned(),
            settings: self.settings.borrow().get().updates.clone(),
            status: self.update_service.borrow().status(),
            closes_private_window: self.has_private_window.get(),
        }
    }
}

impl<E: Engine + 'static> Application<E> {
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
        drop(service);
        self.offer_browser();
    }

    pub(super) fn update_command(&mut self, position: usize, window: WindowId, command: UiCommand) {
        match command {
            UiCommand::SetUpdateSettings { settings } => self.set_update_settings(settings),
            UiCommand::CheckForUpdate => self.shared.update_service.borrow().check(),
            UiCommand::InstallUpdate => {
                self.shared.engine.close_popup(window);
                self.shared.update_service.borrow().install();
            }
            UiCommand::RestartToUpdate => {
                self.shared.engine.close_popup(window);
                self.restart_to_update(position, window);
            }
            UiCommand::CancelDownloadsAndRestart => {
                self.shared.engine.close_popup(window);
                for profile in &self.profiles {
                    profile.cancel_downloads();
                }
                self.close_to_update();
            }
            _ => {}
        }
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
        let is_ready = matches!(status, UpdateStatus::Ready { .. });
        if !is_ready || self.conversion.is_some() {
            return;
        }
        self.close_to_restart(RestartReason::Update);
    }

    /// Closes everything. The profiles that are open now open again afterwards.
    pub(super) fn close_to_restart(&mut self, reason: RestartReason) {
        self.set_restart(Some(reason));
        let open = self.profiles.iter().filter(|open| !open.is_deleted());
        let waiting = self.chooser.iter().flat_map(Chooser::waiting);
        let open: Vec<_> = open.map(Profile::id).chain(waiting).collect();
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
        if let Some(chooser) = &mut self.chooser {
            chooser.give_up();
        }
    }

    pub(super) fn set_restart(&mut self, reason: Option<RestartReason>) {
        let is_restarting = reason.is_some();
        if self.is_restarting != is_restarting {
            self.is_restarting = is_restarting;
            self.shared.update_service.borrow().set_restart(reason);
            if !is_restarting {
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
        WindowEvent::CloseRequested | WindowEvent::Shortcut { .. }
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
            | UiCommand::ChooseMainMenuEntry { .. }
    )
}
