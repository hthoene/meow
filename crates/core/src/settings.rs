//! What the user configured.

use std::collections::{BTreeMap, BTreeSet};

use meow_ui_protocol::{
    Appearance, ConnectionPrivacy, DownloadSettings, ExtensionSettings, FirstProfile, ProfileEntry,
    ProfileId, ProfileLook, ProfileOptions, SearchSettings, TabSettings, UpdateSettings,
    WebsitePrivacy,
};
use serde::{Deserialize, Serialize};

use crate::{
    modules::{ButtonChoices, Values},
    profile::{EMPTY_PAGE, PRIVATE_PAGE},
    shortcut::ChangedShortcuts,
};

/// Settings of one profile. New fields need a default, because older files do not have them.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct Settings {
    pub appearance: Appearance,
    pub search: SearchSettings,
    pub(crate) shortcuts: ChangedShortcuts,
    pub new_tab_address: String,
    /// Otherwise an empty tab takes the place of the last one.
    pub close_window_with_last_tab: bool,
    pub tabs: TabSettings,
    /// Changed settings of the modules, by the identifier of the module.
    pub(crate) modules: BTreeMap<String, Values>,
    pub(crate) module_buttons: ButtonChoices,
    /// Installed add-ons that the user switched off, by their identifiers.
    pub(crate) disabled_add_ons: BTreeSet<String>,
    pub privacy: WebsitePrivacy,
    pub extensions: ExtensionSettings,
    pub downloads: DownloadSettings,
    /// Whether the user wants to use an extension from another program, by its identifier.
    pub(crate) extension_decisions: BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            search: SearchSettings::default(),
            shortcuts: ChangedShortcuts::default(),
            new_tab_address: EMPTY_PAGE.to_owned(),
            close_window_with_last_tab: true,
            tabs: TabSettings::default(),
            modules: BTreeMap::new(),
            module_buttons: ButtonChoices::default(),
            disabled_add_ons: BTreeSet::new(),
            privacy: WebsitePrivacy::default(),
            extensions: ExtensionSettings::default(),
            downloads: DownloadSettings::default(),
            extension_decisions: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// What private windows take over from the profile that was used last. Nothing typed there may leave the computer
    /// before they press Enter.
    pub(crate) fn for_private_windows(last: &Self) -> Self {
        let mut appearance = last.appearance.clone();
        // There are no bookmarks.
        appearance.layout.bookmark_bar = false;
        Self {
            appearance,
            search: SearchSettings {
                suggests: false,
                ..last.search.clone()
            },
            shortcuts: last.shortcuts.clone(),
            new_tab_address: PRIVATE_PAGE.to_owned(),
            ..Self::default()
        }
    }
}

/// What applies to the whole installation. It can be read while every profile is locked, so it must
/// not contain anything about websites. New fields need a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApplicationSettings {
    pub updates: UpdateSettings,
    /// Where to load releases from instead of the official place.
    pub update_address: Option<String>,
    pub connections: ConnectionPrivacy,
    /// All stored profiles. There is always one.
    pub profiles: Vec<ProfileEntry>,
    pub profile_options: ProfileOptions,
    /// The profile that was used last.
    pub last_profile: ProfileId,
    /// The highest number a profile ever had.
    pub(crate) newest_profile: ProfileId,
    /// The profiles that open together with the next start, because Meow restarts for an update.
    pub(crate) reopened_profiles: Vec<ProfileId>,
    /// Profiles that the user deleted, as long as something of them may be left on the disk.
    pub(crate) deleted_profiles: Vec<ProfileId>,
}

impl Default for ApplicationSettings {
    fn default() -> Self {
        Self {
            updates: UpdateSettings::default(),
            update_address: None,
            connections: ConnectionPrivacy::default(),
            profiles: vec![ProfileEntry {
                id: ProfileId::FIRST,
                look: ProfileLook::default(),
            }],
            profile_options: ProfileOptions::default(),
            last_profile: ProfileId::FIRST,
            newest_profile: ProfileId::FIRST,
            reopened_profiles: Vec::new(),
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

    /// Returns a number for a new profile that will never be used for another. `is_free` tells whether
    /// it has no data yet. Others appear if this file was lost.
    pub(crate) fn next_profile(&mut self, is_free: impl Fn(ProfileId) -> bool) -> ProfileId {
        let known = self.profiles.iter().map(|profile| profile.id.0);
        let newest = known.fold(self.newest_profile.0, u32::max);
        let mut id = ProfileId(newest + 1);
        while !is_free(id) {
            id.0 += 1;
        }
        self.newest_profile = id;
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
