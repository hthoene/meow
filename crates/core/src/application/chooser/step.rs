//! What the small window can be about, besides the list of profiles.

use std::sync::Arc;

use meow_files::Progress;
use meow_ui_protocol::{PasswordAction, PasswordProblem, ProfileId, ProfileStep};

use crate::opening::Opening;

/// A profile that waits for the user.
pub(in crate::application) struct Question {
    pub(in crate::application) profile: ProfileId,
    /// What opens in it.
    pub(in crate::application) opening: Opening,
    /// Its files are not in their place, so it needs another try instead of its password.
    pub(in crate::application) is_displaced: bool,
    pub(in crate::application) is_checking: bool,
    /// What was wrong with the last password or try.
    pub(in crate::application) problem: Option<PasswordProblem>,
}

impl Question {
    pub(super) fn step(&self) -> ProfileStep {
        let Self {
            profile,
            is_checking,
            problem,
            ..
        } = *self;
        if self.is_displaced {
            ProfileStep::Displaced {
                profile,
                is_checking,
                has_tried: problem.is_some(),
            }
        } else {
            ProfileStep::Password {
                profile,
                is_checking,
                problem,
            }
        }
    }
}

pub(in crate::application) struct ShownConversion {
    pub(in crate::application) profile: ProfileId,
    pub(in crate::application) action: PasswordAction,
    pub(in crate::application) progress: Arc<Progress>,
    /// What the user has to know about its end. None as long as it runs.
    pub(in crate::application) outcome: Option<Outcome>,
}

#[derive(Clone, Copy)]
pub(in crate::application) enum Outcome {
    Failed(PasswordProblem),
    /// The profile has its password, but a readable copy is left.
    Exposed,
}

impl ShownConversion {
    pub(super) fn step(&self) -> ProfileStep {
        let (profile, action) = (self.profile, self.action);
        match self.outcome {
            Some(Outcome::Failed(problem)) => ProfileStep::Failed {
                profile,
                action,
                problem,
            },
            Some(Outcome::Exposed) => ProfileStep::Exposed { profile },
            None => ProfileStep::Convert {
                profile,
                action,
                percent: self.progress.percent(),
            },
        }
    }
}
