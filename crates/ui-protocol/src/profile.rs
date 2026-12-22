use std::fmt;

use serde::{Deserialize, Serialize};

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
    pub options: ProfileOptions,
}

/// What the window shows in which the user chooses the first profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ProfileChoice {
    pub profiles: Vec<ProfileEntry>,
    /// The profile that was used last.
    pub suggested: ProfileId,
    pub appearance: Appearance,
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
