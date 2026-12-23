use std::fmt;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{Appearance, HexColor};

/// Identifies a profile. The number of a stored one never changes and is never used again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ProfileId(pub u32);

impl ProfileId {
    /// The profile everyone starts with.
    pub const FIRST: Self = Self(1);
}

/// What the user calls a profile. Empty as long as they chose no name, then the interface uses the
/// number. `Debug` hides it to keep it out of logs.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(from = "String")]
#[cfg_attr(test, ts(as = "String"))]
pub struct ProfileName(String);

impl ProfileName {
    /// Longer names are cut off. The interface knows the same limit.
    const MAX_LENGTH: usize = 40;

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ProfileName {
    fn from(name: String) -> Self {
        let name: String = name.trim().chars().take(Self::MAX_LENGTH).collect();
        Self(name.trim_end().to_owned())
    }
}

impl fmt::Debug for ProfileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ProfileName(..)")
    }
}

/// A picture that tells profiles apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ProfileSymbol {
    Briefcase,
    House,
    Book,
    Bag,
    Gamepad,
    Heart,
    Star,
    Cat,
}

/// How the user recognises a profile. This is also the stored form, so new fields need a default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct ProfileLook {
    pub name: ProfileName,
    /// `None` shows the first letter of the name.
    pub symbol: Option<ProfileSymbol>,
    /// `None` keeps the colours of the interface.
    pub color: Option<HexColor>,
}

/// A stored profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ProfileEntry {
    pub id: ProfileId,
    #[serde(default)]
    pub look: ProfileLook,
}

/// Which profile opens when Meow starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FirstProfile {
    /// The one that was used last.
    #[default]
    Last,
    Fixed {
        id: ProfileId,
    },
    /// The user chooses in a small window. Nothing is asked if there is only one profile.
    Ask,
}

/// When the toolbar has a button for the profile.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ProfileButton {
    /// As soon as there are several profiles.
    #[default]
    Automatic,
    Always,
    Never,
}

/// What the user configured about profiles in general. This is also the stored form.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct ProfileOptions {
    pub first: FirstProfile,
    pub button: ProfileButton,
}

/// All profiles, as one window sees them. A guest window learns nothing about them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Profiles {
    /// The profile of the window, or none if it belongs to a guest.
    pub current: Option<ProfileId>,
    pub all: Vec<ProfileEntry>,
    /// The ones with a password. Everything about them except their look is encrypted.
    pub protected: Vec<ProfileId>,
    /// Those of them with an old readable copy that could not be deleted yet.
    pub exposed: Vec<ProfileId>,
    /// Meow restarts to give this one a password, because the engine needs its files until it ends.
    pub needs_restart: Option<ProfileId>,
    /// Whether profiles can have a password on this system.
    pub can_protect: bool,
    pub options: ProfileOptions,
}

/// The password of a profile. `Debug` hides it, and its memory is overwritten afterwards.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(from = "String", into = "String")]
#[cfg_attr(test, ts(as = "String"))]
pub struct Password(Zeroizing<String>);

impl Password {
    /// Meow hands a new password over when it restarts, which must never cut or block it.
    pub const MAX_BYTES: usize = 1024;

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether a profile can get this one.
    #[must_use]
    pub fn is_allowed(&self) -> bool {
        (1..=Self::MAX_BYTES).contains(&self.0.len())
    }
}

impl From<String> for Password {
    fn from(password: String) -> Self {
        Self(password.into())
    }
}

impl From<Password> for String {
    fn from(password: Password) -> Self {
        password.as_str().to_owned()
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password(..)")
    }
}

/// Why a profile does not open, or why its password stays as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum PasswordProblem {
    Wrong,
    /// Checking a password takes 256 MiB for a moment.
    NotEnoughMemory,
    /// The file with the key cannot be read any more, so the profile is lost.
    Damaged,
    /// Passwords do not work on this system.
    Unsupported,
    /// The profile has to close for this, which would cancel its downloads.
    UnfinishedDownloads,
    /// Something else, such as a full disk. The profile is as it was before.
    Failed,
}

/// What the user does with the password of a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum PasswordAction {
    /// Creates a profile that has one from the beginning.
    Create,
    /// Encrypts a profile that had none.
    Protect,
    Change,
    /// Makes the profile readable again.
    Unprotect,
}

/// What the small window without tabs shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ProfileChoice {
    pub profiles: Vec<ProfileEntry>,
    /// The ones that ask for a password.
    pub protected: Vec<ProfileId>,
    /// Those of them with an old readable copy that could not be deleted yet.
    pub exposed: Vec<ProfileId>,
    /// The profile that was used last.
    pub suggested: ProfileId,
    /// That of the suggested profile, or the usual one as long as it is locked.
    pub appearance: Appearance,
    pub step: ProfileStep,
}

/// What the user does in the small window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProfileStep {
    /// Chooses the first profile, or deletes one whose password is forgotten.
    Choose,
    /// Enters the password that opens a profile.
    Password {
        profile: ProfileId,
        /// The answer takes about half a second.
        is_checking: bool,
        /// What was wrong with the last password.
        problem: Option<PasswordProblem>,
    },
    /// Learns that Meow cannot bring the files of a profile to their place yet. They are complete, but
    /// the profile would open empty.
    Displaced {
        profile: ProfileId,
        /// Another try can take half a minute.
        is_checking: bool,
        /// Whether another try did not help either.
        has_tried: bool,
    },
    /// Waits while a profile is encrypted or made readable. The window cannot be closed.
    Convert {
        profile: ProfileId,
        action: PasswordAction,
        /// Up to 100.
        percent: u8,
    },
    /// Learns that a profile was not converted. It is as it was before.
    Failed {
        profile: ProfileId,
        action: PasswordAction,
        problem: PasswordProblem,
    },
    /// Learns that the profile has its password, but an old readable copy could not be deleted.
    Exposed { profile: ProfileId },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_limited() {
        let name = |text: &str| ProfileName::from(text.to_owned()).as_str().to_owned();
        assert_eq!(name("  Work \n"), "Work");
        assert_eq!(name(&"ä".repeat(50)), "ä".repeat(40));
        assert_eq!(name(&format!("{} b", "a".repeat(39))), "a".repeat(39));
    }

    #[test]
    fn a_profile_without_a_look_can_be_read() {
        let entry = serde_json::from_str::<ProfileEntry>(r#"{"id":2}"#).unwrap();
        assert_eq!(entry.look, ProfileLook::default());
    }
}
