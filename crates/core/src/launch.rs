//! What the user wants when they start Meow, also while it is already running.

use std::io;

use meow_ui_protocol::Password;
use tracing::warn;

use crate::{ApplicationSettings, Arguments, Folders, ProfileId};

const PROFILE: &str = "--profile=";
const TEMPORARY: &str = "temporary";
const PROTECT: &str = "--protect-profile=";

/// The arguments of a start.
#[derive(Default, PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct Launch {
    /// None for the profile that was used last.
    pub(crate) profile: Option<RequestedProfile>,
    pub(crate) addresses: Vec<String>,
    protected: Option<ProfileId>,
    password: Option<Password>,
}

/// A profile that gets a password as soon as Meow has started again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Protection {
    pub(crate) profile: ProfileId,
    pub(crate) password: Password,
}

impl Protection {
    /// The argument for the next Meow. It does not contain the password, because other programs can
    /// read arguments. That one has to arrive through [`Launch::receive_password`].
    pub fn argument(&self) -> String {
        format!("{PROTECT}{}", self.profile.0)
    }

    pub fn password(&self) -> &Password {
        &self.password
    }

    pub(crate) fn applies(&self, settings: &ApplicationSettings, folders: &Folders) -> bool {
        settings.has_profile(self.profile) && !folders.protected(self.profile).exists()
    }

    /// Whether this is an argument from an earlier restart. It does not apply again.
    pub fn is_argument(argument: &str) -> bool {
        argument.starts_with(PROTECT)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RequestedProfile {
    Stored(ProfileId),
    /// One that forgets everything in the end.
    Temporary,
}

impl RequestedProfile {
    pub(crate) fn exists(self, settings: &ApplicationSettings) -> bool {
        match self {
            Self::Stored(id) if !settings.has_profile(id) => {
                warn!("the requested profile does not exist");
                false
            }
            _ => true,
        }
    }
}

impl Launch {
    /// Understands `--profile=<number>`, `--profile=temporary` and addresses. Chromium handles
    /// everything else. Like for Chromium, only addresses follow after `--`.
    pub fn from_arguments(Arguments(arguments): Arguments) -> Self {
        let mut launch = Self::default();
        let mut arguments = arguments.into_iter();
        for argument in arguments.by_ref().take_while(|argument| argument != "--") {
            if let Some(profile) = argument.strip_prefix(PROFILE) {
                launch.profile = if profile == TEMPORARY {
                    Some(RequestedProfile::Temporary)
                } else {
                    let id = profile.parse().ok();
                    id.map(|id| RequestedProfile::Stored(ProfileId(id)))
                };
            } else if let Some(profile) = argument.strip_prefix(PROTECT) {
                launch.protected = profile.parse().ok().map(ProfileId);
            } else if !argument.starts_with('-') {
                launch.addresses.push(argument);
            }
        }
        launch.addresses.extend(arguments);
        launch
    }

    /// Calls `receive` if the Meow before this one wants to hand a password over.
    pub fn receive_password(&mut self, receive: impl FnOnce() -> io::Result<String>) {
        if self.protected.is_some() {
            match receive() {
                Ok(password) => {
                    let password = Password::from(password);
                    if password.is_allowed() {
                        self.password = Some(password);
                    } else {
                        warn!("a profile stays without a password, because no usable one arrived");
                    }
                }
                Err(cause) => warn!(kind = ?cause.kind(), "a profile stays without a password"),
            }
        }
    }

    pub(crate) fn take_protection(&mut self) -> Option<Protection> {
        Some(Protection {
            profile: self.protected.take()?,
            password: self.password.take()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handed_over_password_is_never_cut() {
        let received = |password: String| {
            let mut launch =
                Launch::from_arguments(Arguments(vec!["--protect-profile=1".to_owned()]));
            launch.receive_password(|| Ok(password));
            launch.take_protection().is_some()
        };
        assert!(received("x".repeat(Password::MAX_BYTES)));
        assert!(!received("x".repeat(Password::MAX_BYTES + 1)));
        assert!(!received(String::new()));
    }

    #[test]
    fn arguments_name_a_profile_and_addresses() {
        let parse = |arguments: &[&str]| {
            let arguments = arguments.iter().map(|text| (*text).to_owned());
            let launch = Launch::from_arguments(Arguments(arguments.collect()));
            (launch.profile, launch.addresses)
        };
        let stored = RequestedProfile::Stored(ProfileId(2));
        assert_eq!(
            parse(&["--profile=2", "--no-sandbox", "example.org"]),
            (Some(stored), vec!["example.org".to_owned()])
        );
        assert_eq!(
            parse(&["--profile=temporary"]),
            (Some(RequestedProfile::Temporary), vec![])
        );
        assert_eq!(parse(&["--profile=../x"]), (None, vec![]));
        assert_eq!(
            parse(&["--", "--profile=2"]),
            (None, vec!["--profile=2".to_owned()])
        );
    }
}
