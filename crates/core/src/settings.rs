//! What the user configured.

use std::collections::BTreeMap;

use meow_ui_protocol::{
    Appearance, ColorMode, ConnectionPrivacy, ExtensionSettings, FirstProfile, ProfileEntry,
    ProfileId, ProfileLook, ProfileOptions, WebsitePrivacy,
};
use serde::{Deserialize, Serialize};

use crate::modules::Values;

/// Settings of one profile. New fields need a default, because older files do not have them.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct Settings {
    pub appearance: Appearance,
    /// Where the address bar searches. The encoded search terms are appended.
    pub search_address: String,
    pub new_tab_address: String,
    /// Otherwise an empty tab takes the place of the last one.
    pub close_window_with_last_tab: bool,
    /// Changed settings of the modules, by the identifier of the module.
    pub(crate) modules: BTreeMap<String, Values>,
    pub privacy: WebsitePrivacy,
    pub extensions: ExtensionSettings,
    /// Whether the user wants to use an extension from another program, by its identifier.
    pub(crate) extension_decisions: BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            search_address: "https://www.google.com/search?q=".to_owned(),
            new_tab_address: "about:blank".to_owned(),
            close_window_with_last_tab: true,
            modules: BTreeMap::new(),
            privacy: WebsitePrivacy::default(),
            extensions: ExtensionSettings::default(),
            extension_decisions: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn is_dark(&self) -> bool {
        self.appearance.mode != ColorMode::Light
    }
}

/// What applies to the whole installation. It can be read while every profile is locked, so it must
/// not contain anything about websites. New fields need a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApplicationSettings {
    pub updates: UpdateSettings,
    pub connections: ConnectionPrivacy,
    /// All stored profiles. There is always one.
    pub profiles: Vec<ProfileEntry>,
    pub profile_options: ProfileOptions,
    /// The profile that was used last.
    pub last_profile: ProfileId,
    /// The highest number a profile ever had.
    pub(crate) newest_profile: ProfileId,
    /// Profiles that the user deleted, as long as something of them may be left on the disk.
    pub(crate) deleted_profiles: Vec<ProfileId>,
}

impl Default for ApplicationSettings {
    fn default() -> Self {
        Self {
            updates: UpdateSettings::default(),
            connections: ConnectionPrivacy::default(),
            profiles: vec![ProfileEntry {
                id: ProfileId::FIRST,
                look: ProfileLook::default(),
            }],
            profile_options: ProfileOptions::default(),
            last_profile: ProfileId::FIRST,
            newest_profile: ProfileId::FIRST,
            deleted_profiles: Vec::new(),
        }
    }
}

impl ApplicationSettings {
    pub(crate) fn has_profile(&self, id: ProfileId) -> bool {
        self.profiles.iter().any(|profile| profile.id == id)
    }

    /// The profile that was used last, even if someone edited the file.
    pub(crate) fn last_profile(&self) -> ProfileId {
        if self.has_profile(self.last_profile) {
            return self.last_profile;
        }
        let first = self.profiles.first();
        first.map_or(ProfileId::FIRST, |profile| profile.id)
    }

    /// The profile to start with, or none if the user has to be asked.
    pub(crate) fn first_profile(&self) -> Option<ProfileId> {
        match self.profile_options.first {
            FirstProfile::Ask if self.profiles.len() > 1 => None,
            FirstProfile::Fixed { id } if self.has_profile(id) => Some(id),
            _ => Some(self.last_profile()),
        }
    }

    /// `is_free` tells whether a number has no data yet. Others appear if this file was lost.
    pub(crate) fn create_profile(
        &mut self,
        look: ProfileLook,
        is_free: impl Fn(ProfileId) -> bool,
    ) -> ProfileId {
        let known = self.profiles.iter().map(|profile| profile.id.0);
        let newest = known.fold(self.newest_profile.0, u32::max);
        let mut id = ProfileId(newest + 1);
        while !is_free(id) {
            id.0 += 1;
        }
        self.newest_profile = id;
        self.profiles.push(ProfileEntry { id, look });
        id
    }

    /// Returns false if the profile does not exist or is the last one.
    pub(crate) fn delete_profile(&mut self, id: ProfileId) -> bool {
        if self.profiles.len() < 2 || !self.has_profile(id) {
            return false;
        }
        // It may have been created before Meow counted.
        self.newest_profile = self.newest_profile.max(id);
        self.profiles.retain(|profile| profile.id != id);
        self.deleted_profiles.push(id);
        if self.profile_options.first == (FirstProfile::Fixed { id }) {
            self.profile_options.first = FirstProfile::default();
        }
        true
    }
}

/// How Meow gets new versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateSettings {
    pub mode: UpdateMode,
    /// Which releases to follow, for example `stable` or `beta`.
    pub channel: String,
    pub check_interval_hours: u32,
    /// Leaves the rest of the connection to the pages. 0 means no limit.
    pub max_kilobytes_per_second: u32,
    /// Where to load releases from instead of the official place.
    pub address: Option<String>,
}

/// What Meow does about a new version. It is used after the next restart in any case.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateMode {
    #[default]
    Automatic,
    Notify,
    Off,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            mode: UpdateMode::default(),
            channel: "stable".to_owned(),
            check_interval_hours: 4,
            max_kilobytes_per_second: 1000,
            address: None,
        }
    }
}
