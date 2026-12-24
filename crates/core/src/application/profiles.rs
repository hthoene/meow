//! What the user does with whole profiles.

use std::rc::Rc;

use meow_ui_protocol::{Password, ProfileEntry, ProfileId, ProfileLook, ProfileOptions};

use super::{Application, chooser::Chooser};
use crate::{
    Launch, WindowId,
    engine::Engine,
    launch::RequestedProfile,
    opening::Opening,
    profile::{Profile, ProfileData},
};

impl<E: Engine + 'static> Application<E> {
    /// Opens it where the user expects them, or only shows what is open.
    pub(super) fn launch(&mut self, launch: Launch) {
        let requested = launch.profile.filter(|profile| self.exists(*profile));
        if let Some(requested) = requested {
            self.open(requested, launch.opening);
        } else if let Some(profile) = self.usable_profile() {
            profile.launch(launch.opening);
        } else if let Some(conversion) = &self.conversion {
            self.open(
                RequestedProfile::Stored(conversion.profile()),
                launch.opening,
            );
        } else if let Some(chooser) = self.chooser.as_mut().filter(|open| open.has_content()) {
            chooser.launch(launch.opening);
        } else {
            self.open_last(launch.opening);
        }
    }

    /// The one that was used last and stays open.
    fn usable_profile(&mut self) -> Option<&mut Profile<E>> {
        let conversion = self.conversion.as_ref().map(super::Conversion::profile);
        let mut profiles = self.profiles.iter_mut();
        profiles.find(|open| !open.is_deleted() && Some(open.id()) != conversion)
    }

    pub(super) fn exists(&self, profile: RequestedProfile) -> bool {
        profile.exists(self.shared.settings.borrow().get())
    }

    pub(super) fn add(&mut self, data: ProfileData, opening: Opening) {
        let mut profile = Profile::open(Rc::clone(&self.shared), data);
        profile.begin_with(opening);
        self.profiles.insert(0, profile);
        self.notice_private_window();
    }

    /// Shows the last window of a profile, or opens the first one.
    pub(super) fn open(&mut self, requested: RequestedProfile, opening: Opening) {
        if let RequestedProfile::Stored(id) = requested
            && self.is_converting(id)
        {
            self.open_after_conversion(opening);
            return;
        }
        let is_requested = |open: &&mut Profile<E>| match requested {
            RequestedProfile::Stored(id) => open.id() == id,
            RequestedProfile::Temporary => open.is_temporary(),
        };
        if let Some(profile) = self.profiles.iter_mut().find(is_requested) {
            profile.launch(opening);
            return;
        }
        let data = match requested {
            RequestedProfile::Stored(id) => {
                let folder = self.shared.environment.folders.protected(id);
                if folder.exists() {
                    self.ask_password(id, opening);
                    return;
                }
                if folder.is_displaced() {
                    self.ask_to_recover(id, opening);
                    return;
                }
                ProfileData::stored(id, &self.shared.environment)
            }
            RequestedProfile::Temporary => {
                let last = self.last_settings();
                ProfileData::temporary(self.next_temporary(), &last, &self.shared.environment)
            }
        };
        self.add(data, opening);
    }

    fn open_last(&mut self, opening: Opening) {
        let last = self.shared.settings.borrow().get().last_profile();
        self.open(RequestedProfile::Stored(last), opening);
    }

    /// Lets the user choose the profile.
    pub(super) fn ask(&mut self, opening: Opening) {
        self.with_chooser(|chooser| chooser.show_list(opening));
    }

    /// Does something with the small window, which opens if necessary.
    pub(super) fn with_chooser(&mut self, action: impl FnOnce(&mut Chooser<E>)) {
        if self.chooser.is_none() {
            let id = self.next_temporary();
            self.chooser = Some(Chooser::open(Rc::clone(&self.shared), id));
        }
        if let Some(chooser) = &mut self.chooser {
            action(chooser);
        }
    }

    /// Called after another window has opened, because the engine would end without any.
    pub(super) fn close_unused_chooser(&self) {
        if let Some(chooser) = self.chooser.as_ref().filter(|open| !open.has_content()) {
            chooser.close();
        }
    }

    /// The user has chosen a profile from the list. If it is locked, the same window asks for its
    /// password.
    pub(super) fn choose(&mut self, id: ProfileId, opening: Opening) {
        let requested = RequestedProfile::Stored(id);
        if self.exists(requested) {
            self.open(requested, opening);
            if let Some(chooser) = &mut self.chooser
                && !chooser.waiting().any(|waiting| waiting == id)
            {
                chooser.take_list();
            }
            self.close_unused_chooser();
        }
    }

    pub(super) fn switch_profile(&mut self, id: ProfileId) {
        let requested = RequestedProfile::Stored(id);
        if self.exists(requested) {
            self.open(requested, Opening::default());
        }
    }

    /// The new profile looks like the one at `position` until the user changes it.
    pub(super) fn create_profile(
        &mut self,
        position: usize,
        window: WindowId,
        look: ProfileLook,
        password: Option<Password>,
    ) {
        let creator = self.profiles.get(position);
        let appearance = creator.map(|creator| creator.appearance().clone());
        let appearance = appearance.unwrap_or_default();
        if let Some(password) = password {
            self.create_protected(window, look, password, appearance);
            return;
        }
        let mut data = self.create_stored(look);
        data.set_appearance(appearance);
        self.add(data, Opening::default());
        self.show_profiles();
    }

    fn create_stored(&self, look: ProfileLook) -> ProfileData {
        let environment = &self.shared.environment;
        let id = self.shared.settings.borrow_mut().update(|settings| {
            let id = settings.next_profile(|id| !environment.folders.has_data(id));
            settings.profiles.push(ProfileEntry { id, look });
            id
        });
        ProfileData::stored(id, environment)
    }

    pub(super) fn change_profile(&mut self, id: ProfileId, look: ProfileLook) {
        self.shared.settings.borrow_mut().update(|settings| {
            let mut profiles = settings.profiles.iter_mut();
            if let Some(profile) = profiles.find(|profile| profile.id == id) {
                profile.look = look;
            }
        });
        self.show_profiles();
    }

    pub(super) fn set_profile_options(&mut self, options: ProfileOptions) {
        self.shared
            .settings
            .borrow_mut()
            .update(|settings| settings.profile_options = options);
        self.show_profiles();
    }

    /// Deletes a profile from the list in the small window, where only those with a password can be
    /// deleted. A new one replaces the last one, because there is always one.
    pub(super) fn delete_locked(&mut self, id: ProfileId) {
        let is_protected = self.shared.environment.folders.protected(id).exists();
        if self.check_idle(id, is_protected).is_err() {
            return;
        }
        let is_last = self.shared.settings.borrow().get().profiles.len() == 1;
        if is_last {
            let chooser = self.chooser.as_mut();
            let opening = chooser.map_or_default(Chooser::take_list);
            let data = self.create_stored(ProfileLook::default());
            self.add(data, opening);
        }
        self.delete_profile(id);
    }

    pub(super) fn delete_profile(&mut self, id: ProfileId) {
        if self.is_converting(id) || self.background.is_busy(id) {
            return;
        }
        let mut settings = self.shared.settings.borrow_mut();
        let is_deleted = settings.update(|settings| settings.delete_profile(id));
        drop(settings);
        if !is_deleted {
            return;
        }
        if self.profiles.iter().any(|open| open.id() == id) {
            // Meow would end together with its last window.
            let is_other = |open: &Profile<E>| open.id() != id && !open.is_deleted();
            if !self.profiles.iter().any(is_other) {
                self.open_last(Opening::default());
            }
            if let Some(profile) = self.profiles.iter_mut().find(|open| open.id() == id) {
                profile.delete();
            }
            self.remove_closed();
        } else {
            self.remove_data(id);
        }
        if let Some(chooser) = &mut self.chooser {
            chooser.forget(id);
        }
        self.show_profiles();
        self.close_unused_chooser();
    }

    /// Lets go of profiles without windows, and of the data if the profile was deleted.
    pub(super) fn remove_closed(&mut self) {
        let closed: Vec<_> = self
            .profiles
            .extract_if(.., |open| open.is_over())
            .collect();
        for profile in closed {
            let (id, is_deleted) = (profile.id(), profile.is_deleted());
            // Modules store what is left when they end.
            drop(profile);
            if is_deleted {
                self.remove_data(id);
            } else if self.is_converting(id) {
                self.await_release(id);
            }
        }
        self.notice_private_window();
    }

    fn remove_data(&mut self, id: ProfileId) {
        self.removals.retain(|removal| !removal.is_finished());
        let environment = &self.shared.environment;
        let removal = environment
            .folders
            .remove_profile(id, environment.app_entries);
        self.removals.push(removal);
    }

    pub(super) fn show_profiles(&self) {
        for profile in &self.profiles {
            profile.show_profiles();
        }
        if let Some(chooser) = &self.chooser {
            chooser.show_choice();
        }
    }

    fn next_temporary(&mut self) -> ProfileId {
        let id = self.next_temporary;
        self.next_temporary.0 -= 1;
        id
    }
}
