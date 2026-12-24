//! A profile whose files are not in their place after a crash.
//!
//! It would open empty and save nothing. So the small window tells the user instead, and lets them try
//! again or choose another profile.

use meow_ui_protocol::PasswordProblem;
use tracing::warn;

use super::{Application, chooser::Question};
use crate::opening::Opening;
use crate::{ProfileId, engine::Engine, launch::RequestedProfile};

impl<E: Engine + 'static> Application<E> {
    pub(super) fn ask_to_recover(&mut self, profile: ProfileId, opening: Opening) {
        let question = Question {
            profile,
            opening,
            is_displaced: true,
            // The user may have gone to the list and back during a try.
            is_checking: self.background.is_busy(profile),
            problem: None,
        };
        self.with_chooser(|chooser| chooser.ask(question));
    }

    pub(super) fn recover(&mut self, id: ProfileId) {
        let Some(chooser) = &mut self.chooser else {
            return;
        };
        if self.background.is_busy(id) || !chooser.begin_check(id) {
            return;
        }
        let folder = self.shared.environment.folders.protected(id);
        let recover = move || {
            if let Err(cause) = folder.recover() {
                warn!(kind = ?cause.kind(), "a profile could not be recovered completely");
            }
            folder.is_displaced()
        };
        self.in_background(id, recover, move |application, is_displaced| {
            application.finish_recovery(id, is_displaced);
        });
    }

    fn finish_recovery(&mut self, id: ProfileId, is_displaced: bool) {
        // The user may have closed the window meanwhile.
        let Some(chooser) = &mut self.chooser else {
            return;
        };
        if is_displaced {
            chooser.reject(id, PasswordProblem::Failed);
            return;
        }
        let requested = RequestedProfile::Stored(id);
        if let Some(opening) = chooser.take_question(id)
            && self.exists(requested)
        {
            // It may have a password.
            self.open(requested, opening);
        }
        self.close_unused_chooser();
    }
}
