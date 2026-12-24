//! What the user does with passwords of profiles.

use meow_files::{Files, PasswordError};
use meow_ui_protocol::{
    Appearance, Password, PasswordAction, PasswordProblem, ProfileEntry, ProfileId, ProfileLook,
    UiEvent,
};
use tracing::{error, warn};

use super::{Application, chooser::Question};
use crate::opening::Opening;
use crate::{WindowId, engine::Engine, launch::RequestedProfile, profile::ProfileData};

/// What the user learns about a failure.
pub(super) fn describe(cause: &PasswordError) -> PasswordProblem {
    if !matches!(cause, PasswordError::Wrong) {
        warn!(%cause, "a password did not work");
    }
    match cause {
        PasswordError::Wrong => PasswordProblem::Wrong,
        PasswordError::NotEnoughMemory => PasswordProblem::NotEnoughMemory,
        PasswordError::Damaged => PasswordProblem::Damaged,
        PasswordError::Files(_) => PasswordProblem::Failed,
    }
}

impl<E: Engine + 'static> Application<E> {
    /// Opens a locked profile once the user has entered its password.
    pub(super) fn ask_password(&mut self, profile: ProfileId, opening: Opening) {
        let is_possible = self.shared.engine.can_protect_profiles();
        let question = Question {
            profile,
            opening,
            is_displaced: false,
            is_checking: false,
            problem: (!is_possible).then_some(PasswordProblem::Unsupported),
        };
        self.with_chooser(|chooser| chooser.ask(question));
    }

    pub(super) fn unlock(&mut self, id: ProfileId, password: Password) {
        let Some(chooser) = &mut self.chooser else {
            return;
        };
        if !self.shared.engine.can_protect_profiles()
            || self.background.is_busy(id)
            || !chooser.begin_check(id)
        {
            return;
        }
        let folder = self.shared.environment.folders.protected(id);
        let unlock = move || folder.unlock(password.as_str());
        self.in_background(id, unlock, move |application, result| {
            application.finish_unlock(id, result);
        });
    }

    fn finish_unlock(&mut self, id: ProfileId, result: Result<Files, PasswordError>) {
        // The user may have closed the window meanwhile.
        let Some(chooser) = &mut self.chooser else {
            return;
        };
        match result {
            Ok(files) => {
                if let Some(opening) = chooser.take_question(id)
                    && self.exists(RequestedProfile::Stored(id))
                {
                    let data = ProfileData::unlocked(id, files, &self.shared.environment);
                    self.add(data, opening);
                }
                self.close_unused_chooser();
            }
            Err(cause) => chooser.reject(id, describe(&cause)),
        }
    }

    /// The new profile looks like `appearance` says until the user changes it.
    pub(super) fn create_protected(
        &mut self,
        window: WindowId,
        look: ProfileLook,
        password: Password,
        appearance: Appearance,
    ) {
        let action = PasswordAction::Create;
        if let Err(problem) = self.check_new(&password) {
            self.answer(window, action, Some(problem));
            return;
        }
        let folders = &self.shared.environment.folders;
        let mut settings = self.shared.settings.borrow_mut();
        let id = settings.update(|settings| settings.next_profile(|id| !folders.has_data(id)));
        drop(settings);
        let folder = folders.protected(id);
        let create = move || folder.create(password.as_str());
        self.in_background(id, create, move |application, created| {
            let created = created.map_err(|cause| describe(&cause));
            application.answer(window, action, created.as_ref().err().copied());
            let Ok(files) = created else { return };
            let mut settings = application.shared.settings.borrow_mut();
            settings.update(|settings| settings.profiles.push(ProfileEntry { id, look }));
            drop(settings);
            let environment = &application.shared.environment;
            let mut data = ProfileData::unlocked(id, files, environment);
            data.set_appearance(appearance);
            application.add(data, Opening::default());
            application.show_profiles();
        });
    }

    pub(super) fn change_password(
        &mut self,
        window: WindowId,
        id: ProfileId,
        current: Password,
        new: Password,
    ) {
        let action = PasswordAction::Change;
        let folder = self.shared.environment.folders.protected(id);
        let checked = self.check_new(&new);
        if let Err(problem) = checked.and_then(|()| self.check_idle(id, folder.exists())) {
            self.answer(window, action, Some(problem));
            return;
        }
        let change = move || folder.change_password(current.as_str(), new.as_str());
        self.in_background(id, change, move |application, result| {
            let problem = result.err().map(|cause| describe(&cause));
            application.answer(window, action, problem);
        });
    }

    /// The interface sends neither empty passwords nor ones that nobody would type.
    pub(super) fn check_new(&self, password: &Password) -> Result<(), PasswordProblem> {
        if !self.shared.engine.can_protect_profiles() {
            Err(PasswordProblem::Unsupported)
        } else if !password.is_allowed() {
            Err(PasswordProblem::Failed)
        } else {
            Ok(())
        }
    }

    /// Whether the password of a profile can change now. `is_fitting` tells whether it has one, or
    /// none if it gets its first one.
    pub(super) fn check_idle(
        &self,
        id: ProfileId,
        is_fitting: bool,
    ) -> Result<(), PasswordProblem> {
        let is_idle = !self.background.is_busy(id) && !self.is_converting(id);
        if is_fitting && is_idle && self.exists(RequestedProfile::Stored(id)) {
            Ok(())
        } else {
            Err(PasswordProblem::Failed)
        }
    }

    pub(super) fn answer(
        &self,
        window: WindowId,
        action: PasswordAction,
        problem: Option<PasswordProblem>,
    ) {
        match serde_json::to_string(&UiEvent::PasswordAnswered { action, problem }) {
            Ok(message) => self.shared.engine.send_to_interface(window, &message),
            Err(cause) => error!(%cause, "cannot encode a message for the interface"),
        }
    }
}
