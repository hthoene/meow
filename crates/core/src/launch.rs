//! What the user wants when they start Meow, also while it is already running.

use tracing::warn;

use crate::{ApplicationSettings, ProfileId};

const PROFILE: &str = "--profile=";
const TEMPORARY: &str = "temporary";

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
    /// everything else. `arguments` do not contain the program itself.
    pub fn from_arguments(arguments: impl IntoIterator<Item = String>) -> Self {
        let mut launch = Self::default();
        for argument in arguments {
            if let Some(profile) = argument.strip_prefix(PROFILE) {
                launch.profile = if profile == TEMPORARY {
                    Some(RequestedProfile::Temporary)
                } else {
                    let id = profile.parse().ok();
                    id.map(|id| RequestedProfile::Stored(ProfileId(id)))
                };
            } else if !argument.starts_with('-') {
                launch.addresses.push(argument);
            }
        }
        launch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_name_a_profile_and_addresses() {
        let parse = |arguments: &[&str]| {
            let launch = Launch::from_arguments(arguments.iter().map(|text| (*text).to_owned()));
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
    }
}
