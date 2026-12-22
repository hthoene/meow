//! What the user does with whole profiles.

use std::rc::Rc;

use meow_ui_protocol::{ProfileId, ProfileLook, ProfileOptions};

use super::{Application, chooser::Chooser};
use crate::{
    Launch,
    engine::Engine,
    launch::RequestedProfile,
    profile::{Profile, ProfileData},
};

impl<E: Engine> Application<E> {
    /// Opens addresses where the user expects them, or only shows what is open.
    pub(super) fn launch(&mut self, launch: Launch) {
        let requested = launch.profile.filter(|profile| self.exists(*profile));
        if let Some(requested) = requested {
            self.open(requested, launch.addresses);
        } else if let Some(chooser) = &mut self.chooser {
            chooser.launch(launch.addresses);
        } else if let Some(profile) = self.profiles.iter_mut().find(|open| !open.is_deleted()) {
            profile.launch(launch.addresses);
        } else {
            self.open_last(launch.addresses);
        }
    }

    fn exists(&self, profile: RequestedProfile) -> bool {
        profile.exists(self.shared.settings.borrow().get())
    }

    /// Shows the last window of a profile, or opens the first one.
    pub(super) fn open(&mut self, requested: RequestedProfile, addresses: Vec<String>) {
        let is_requested = |open: &&mut Profile<E>| match requested {
            RequestedProfile::Stored(id) => open.id() == id,
            RequestedProfile::Temporary => open.is_temporary(),
        };
        if let Some(profile) = self.profiles.iter_mut().find(is_requested) {
            profile.launch(addresses);
            return;
        }
        let data = match requested {
            RequestedProfile::Stored(id) => ProfileData::stored(id, &self.shared.environment),
            RequestedProfile::Temporary => {
                let appearance = self.last_appearance();
                ProfileData::temporary(self.next_temporary(), appearance, &self.shared.environment)
            }
        };
        self.add(data, addresses);
    }

    fn open_last(&mut self, addresses: Vec<String>) {
        let last = self.shared.settings.borrow().get().last_profile();
        self.open(RequestedProfile::Stored(last), addresses);
    }

    /// Lets the user choose the profile.
    pub(super) fn ask(&mut self, addresses: Vec<String>) {
        let id = self.next_temporary();
        self.chooser = Some(Chooser::open(Rc::clone(&self.shared), id, addresses));
    }

    pub(super) fn choose(&mut self, id: ProfileId, addresses: Vec<String>) {
        let requested = RequestedProfile::Stored(id);
        if self.exists(requested) {
            // The engine would end if the window closed before.
            self.open(requested, addresses);
            if let Some(chooser) = &self.chooser {
                chooser.close();
            }
        }
    }

    pub(super) fn switch_profile(&mut self, id: ProfileId) {
        let requested = RequestedProfile::Stored(id);
        if self.exists(requested) {
            self.open(requested, Vec::new());
        }
    }

    /// The new profile looks like the one at `position` until the user changes it.
    pub(super) fn create_profile(&mut self, position: usize, look: ProfileLook) {
        let environment = &self.shared.environment;
        let folders = &environment.folders;
        let id =
            self.shared.settings.borrow_mut().update(|settings| {
                settings.create_profile(look, |id| !folders.profile(id).exists())
            });
        let mut data = ProfileData::stored(id, environment);
        if let Some(creator) = self.profiles.get(position) {
            data.set_appearance(creator.appearance().clone());
        }
        self.add(data, Vec::new());
        self.show_profiles();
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

    pub(super) fn delete_profile(&mut self, id: ProfileId) {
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
                self.open_last(Vec::new());
            }
            if let Some(profile) = self.profiles.iter_mut().find(|open| open.id() == id) {
                profile.delete();
            }
            self.remove_closed();
        } else {
            self.remove_data(id);
        }
        self.show_profiles();
    }

    /// Lets go of profiles without windows, and of the data if the profile was deleted.
    pub(super) fn remove_closed(&mut self) {
        let closed: Vec<_> = self
            .profiles
            .extract_if(.., |open| open.is_over())
            .collect();
        for profile in closed {
            let deleted = profile.is_deleted().then(|| profile.id());
            // Modules store what is left when they end.
            drop(profile);
            if let Some(id) = deleted {
                self.remove_data(id);
            }
        }
        self.notice_guest();
    }

    fn remove_data(&mut self, id: ProfileId) {
        self.removals.retain(|removal| !removal.is_finished());
        let folder = self.shared.environment.folders.profile(id);
        self.removals.extend(folder.remove());
    }

    fn show_profiles(&self) {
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
