//! Encrypts a profile or makes it readable again.
//!
//! Nobody may use the profile meanwhile. So its windows close like for a restart, the engine lets go of
//! its files, and afterwards it opens again with the same tabs. A small window shows the progress and
//! keeps Meow running. If the engine cannot let go, Meow restarts and does it first of all.

use std::sync::Arc;

use meow_files::{Files, PasswordError, Progress, ProtectedFolder};
use meow_ui_protocol::{Password, PasswordAction, PasswordProblem, ProfileId};

use super::{
    Application, Shared,
    chooser::{Outcome, ShownConversion},
    passwords::describe,
};
use crate::opening::Opening;
use crate::{
    Protection, RestartReason, WindowId,
    engine::Engine,
    launch::RequestedProfile,
    profile::{Profile, ProfileData},
};

pub(super) struct Conversion {
    profile: ProfileId,
    /// Only `Protect` or `Unprotect`.
    action: PasswordAction,
    password: Password,
    progress: Arc<Progress>,
    /// Whether the profile was open, or someone wanted to open it.
    reopens: bool,
    opening: Opening,
}

impl Conversion {
    pub(super) fn profile(&self) -> ProfileId {
        self.profile
    }
}

/// What comes out, whether it worked or not.
struct Converted {
    /// The files if the profile has a password now. None if it has none, or does not open.
    files: Option<Files>,
    result: Result<(), PasswordError>,
}

fn convert(
    folder: &ProtectedFolder,
    action: PasswordAction,
    password: &Password,
    progress: &Progress,
) -> Converted {
    let password = password.as_str();
    if action == PasswordAction::Protect {
        return match folder.protect(password, progress) {
            Ok(files) => Converted {
                files: Some(files),
                result: Ok(()),
            },
            Err(cause) => Converted {
                files: None,
                result: Err(cause),
            },
        };
    }
    let result = folder.unprotect(password, progress);
    let files = result.is_err().then(|| folder.unlock(password).ok());
    Converted {
        files: files.flatten(),
        result,
    }
}

impl<E: Engine> Shared<E> {
    /// Whether the profile can only get a password after a restart.
    pub(super) fn needs_restart(&self, id: ProfileId) -> bool {
        let folder = self.environment.folders.protected(id);
        self.engine.keeps_open(folder.used_path())
    }
}

impl<E: Engine + 'static> Application<E> {
    pub(super) fn protect(&mut self, window: WindowId, id: ProfileId, password: Password) {
        let action = PasswordAction::Protect;
        let has_none = !self.shared.environment.folders.protected(id).exists();
        let checked = self.check_new(&password);
        let checked = checked.and_then(|()| self.check_idle(id, has_none));
        self.begin_conversion(window, checked, id, action, password);
    }

    pub(super) fn unprotect(&mut self, window: WindowId, id: ProfileId, current: Password) {
        let action = PasswordAction::Unprotect;
        let folder = self.shared.environment.folders.protected(id);
        if let Err(problem) = self.check_idle(id, folder.exists()) {
            self.answer(window, action, Some(problem));
            return;
        }
        // Nothing closes because of a wrong password.
        let check = move || (folder.unlock(current.as_str()).map(drop), current);
        self.in_background(id, check, move |application, (result, current)| {
            let checked = result.map_err(|cause| describe(&cause));
            application.begin_conversion(window, checked, id, action, current);
        });
    }

    fn begin_conversion(
        &mut self,
        window: WindowId,
        checked: Result<(), PasswordProblem>,
        id: ProfileId,
        action: PasswordAction,
        password: Password,
    ) {
        let restarts = action == PasswordAction::Protect && self.shared.needs_restart(id);
        let is_free = self.conversion.is_none() && !self.is_restarting;
        let checked = checked.and(is_free.then_some(()).ok_or(PasswordProblem::Failed));
        let profiles = self.profiles.iter();
        let mut closing = profiles.filter(|open| restarts || open.id() == id);
        let downloads = closing.any(Profile::has_unfinished_downloads);
        let checked = checked.and(if downloads {
            Err(PasswordProblem::UnfinishedDownloads)
        } else {
            Ok(())
        });
        self.answer(window, action, checked.err());
        if checked.is_err() {
            return;
        }
        if restarts {
            let profile = id;
            let protection = Protection { profile, password };
            self.close_to_restart(RestartReason::Protection(protection));
            return;
        }
        let is_open = self.profiles.iter().any(|open| open.id() == id);
        self.show_conversion(id, action, password, is_open);
        if let Some(open) = self.profiles.iter_mut().find(|open| open.id() == id) {
            open.close_windows();
            self.remove_closed();
        } else {
            self.await_release(id);
        }
    }

    /// Meow has restarted for this, so the engine does not use the profile yet.
    pub(super) fn begin_with_protection(&mut self, protection: Protection, reopens: bool) {
        let Protection { profile, password } = protection;
        self.show_conversion(profile, PasswordAction::Protect, password, reopens);
        self.convert(profile, true);
    }

    fn show_conversion(
        &mut self,
        id: ProfileId,
        action: PasswordAction,
        password: Password,
        reopens: bool,
    ) {
        let progress = Arc::<Progress>::default();
        let shown = ShownConversion {
            profile: id,
            action,
            progress: Arc::clone(&progress),
            outcome: None,
        };
        self.with_chooser(|chooser| chooser.show_conversion(shown));
        self.conversion = Some(Conversion {
            profile: id,
            action,
            password,
            progress,
            reopens,
            opening: Opening::default(),
        });
    }

    pub(super) fn is_converting(&self, id: ProfileId) -> bool {
        let conversion = self.conversion.as_ref();
        conversion.is_some_and(|conversion| conversion.profile == id)
    }

    /// Called once no window of the profile is open any more.
    pub(super) fn await_release(&self, id: ProfileId) {
        let folder = self.shared.environment.folders.protected(id);
        self.shared.engine.await_release(id, folder.used_path());
    }

    /// The user goes on in a window that was about to close.
    pub(super) fn abandon_conversion(&mut self, position: usize) {
        let Some(profile) = self.profiles.get_mut(position) else {
            return;
        };
        let id = profile.id();
        if self
            .conversion
            .take_if(|known| known.profile == id)
            .is_some()
        {
            profile.abandon_restart();
            if let Some(chooser) = &mut self.chooser {
                chooser.end_conversion(None);
            }
            self.close_unused_chooser();
        }
    }

    /// Opens the addresses once the profile can be used again.
    pub(super) fn open_after_conversion(&mut self, opening: Opening) {
        if let Some(conversion) = &mut self.conversion {
            conversion.reopens = true;
            conversion.opening.append(opening);
        }
        if let Some(chooser) = &self.chooser {
            chooser.focus();
        }
    }

    /// The engine has closed the files of a profile, or still uses them after a long time.
    pub(super) fn convert(&mut self, id: ProfileId, is_released: bool) {
        let Some(conversion) = self.conversion.as_ref().filter(|known| known.profile == id) else {
            return;
        };
        if self.background.is_busy(id) {
            return;
        }
        if !is_released {
            let in_use = std::io::Error::from(std::io::ErrorKind::ResourceBusy);
            self.finish_conversion(Converted {
                files: None,
                result: Err(in_use.into()),
            });
            return;
        }
        let folder = self.shared.environment.folders.protected(id);
        let (action, password) = (conversion.action, conversion.password.clone());
        let progress = Arc::clone(&conversion.progress);
        let convert = move || convert(&folder, action, &password, &progress);
        self.in_background(id, convert, Self::finish_conversion);
    }

    fn finish_conversion(&mut self, converted: Converted) {
        let Some(conversion) = self.conversion.take() else {
            return;
        };
        let Conversion {
            profile: id,
            reopens,
            opening,
            ..
        } = conversion;
        let environment = &self.shared.environment;
        let folder = environment.folders.protected(id);
        self.shared.engine.end_release(folder.used_path());
        let result = converted.result.map_err(|cause| describe(&cause));
        let outcome = match result {
            // The question about it tells everything.
            _ if folder.is_displaced() => None,
            Err(problem) => Some(Outcome::Failed(problem)),
            Ok(()) => folder.has_readable_rest().then_some(Outcome::Exposed),
        };
        if let Some(files) = converted.files.filter(|_| reopens) {
            let data = ProfileData::unlocked(id, files, environment);
            self.add(data, opening);
        } else if reopens || folder.is_displaced() {
            self.open(RequestedProfile::Stored(id), opening);
        }
        if let Some(chooser) = &mut self.chooser {
            chooser.end_conversion(outcome);
        }
        self.show_profiles();
        // The engine would end if this window closed before the others open.
        self.close_unused_chooser();
    }
}
