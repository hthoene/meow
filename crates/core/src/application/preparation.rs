//! What already happens while the engine starts.

use std::{mem::take, path::PathBuf, sync::Arc};

use meow_module_api::{ModuleEntry, system::Clipboard};
use meow_other_browsers::Place;
use meow_ui_protocol::Platform;

use crate::{
    AddOnRunner, AppEntries, ApplicationSettings, Clock, DefaultBrowserService, FileOpener,
    Folders, Launch, ProfileId, Programs, Settings, Store,
    launch::{Protection, RequestedProfile},
    profile::ProfileData,
    removal::Removal,
    secrets::Secrets,
};

/// What stays the same while Meow runs.
#[expect(missing_debug_implementations, reason = "the clipboard has none")]
pub struct Environment {
    pub folders: Folders,
    pub platform: Platform,
    /// Language of the system as a BCP 47 tag.
    pub language: String,
    pub version: &'static str,
    /// The modules that are part of this Meow.
    pub modules: &'static [ModuleEntry],
    /// Runs the add-ons that the user installed.
    pub add_ons: &'static dyn AddOnRunner,
    /// Asked on the threads of modules, because another program may answer slowly.
    pub clipboard: Arc<dyn Clipboard + Send + Sync>,
    pub clock: Clock,
    pub secrets: &'static dyn Secrets,
    pub file_opener: &'static dyn FileOpener,
    pub programs: &'static dyn Programs,
    pub default_browser: &'static dyn DefaultBrowserService,
    /// Shows installed websites as programs.
    pub app_entries: &'static dyn AppEntries,
    /// Where other browsers would store their data on this system.
    pub other_browsers: fn() -> Vec<Place>,
}

impl Environment {
    /// The settings of the profile that was used last. Windows without a stored profile look the same.
    /// Those of a locked profile are a secret, so these windows look as usual then.
    pub(super) fn last_settings(&self, settings: &ApplicationSettings) -> Settings {
        let last = settings.last_profile();
        if self.folders.protected(last).exists() {
            return Settings::default();
        }
        Store::read(&self.folders.profile(last).settings())
    }
}

/// What opens first.
pub(super) enum First {
    Profile(Box<ProfileData>),
    /// The profile gets a password before.
    Unprotected(Protection),
    /// The small window asks about this profile first.
    Waiting(ProfileId),
    /// The user has to choose the profile.
    Ask,
}

impl First {
    fn new(
        requested: Option<RequestedProfile>,
        settings: &Store<ApplicationSettings>,
        environment: &Environment,
    ) -> Self {
        match requested {
            None => Self::Ask,
            Some(RequestedProfile::Temporary) => {
                let last = environment.last_settings(settings.get());
                let data = ProfileData::temporary(FIRST_TEMPORARY, &last, environment);
                Self::Profile(data.into())
            }
            Some(RequestedProfile::Stored(id)) => {
                let folder = environment.folders.protected(id);
                if folder.exists() || folder.is_displaced() {
                    Self::Waiting(id)
                } else {
                    Self::Profile(ProfileData::stored(id, environment).into())
                }
            }
        }
    }
}

/// What can already happen while the engine starts.
#[expect(missing_debug_implementations, reason = "it contains settings")]
pub struct Preparation {
    pub(super) environment: Environment,
    pub(super) settings: Store<ApplicationSettings>,
    pub(super) launch: Launch,
    pub(super) first: First,
    /// Profiles that were open before Meow restarted.
    pub(super) reopened: Vec<ProfileId>,
    pub(super) removals: Vec<Removal>,
}

impl Preparation {
    /// Opens the settings and starts the modules of the first profile. Only one process may do that
    /// at a time.
    pub fn new(environment: Environment, mut launch: Launch) -> Self {
        environment.folders.clean_up();
        let mut settings = Store::<ApplicationSettings>::open(environment.folders.application());
        let removals = remove_deleted(&mut settings, &environment);
        let requested = launch.profile;
        let requested = requested.filter(|profile| profile.exists(settings.get()));
        let reopened = take_reopened(&mut settings);
        let first = reopened.first().copied();
        let first = first.or_else(|| settings.get().first_profile());
        let first = match launch.take_protection() {
            Some(protection) if protection.applies(settings.get(), &environment.folders) => {
                First::Unprotected(protection)
            }
            _ => First::new(
                requested.or(first.map(RequestedProfile::Stored)),
                &settings,
                &environment,
            ),
        };
        Self {
            environment,
            settings,
            launch,
            first,
            reopened,
            removals,
        }
    }

    pub fn settings(&self) -> &ApplicationSettings {
        self.settings.get()
    }

    /// The folder of the first profile if it opens at once. The engine can begin with it.
    pub fn first_profile(&self) -> Option<PathBuf> {
        match &self.first {
            First::Profile(first) if !first.is_temporary() => {
                let folder = self.environment.folders.protected(first.id());
                Some(folder.used_path().to_owned())
            }
            _ => None,
        }
    }
}

/// The profiles that have to open again, because Meow restarted.
fn take_reopened(settings: &mut Store<ApplicationSettings>) -> Vec<ProfileId> {
    if settings.get().reopened_profiles.is_empty() {
        return Vec::new();
    }
    let mut profiles = settings.update(|settings| take(&mut settings.reopened_profiles));
    profiles.retain(|profile| settings.get().has_profile(*profile));
    profiles
}

/// Continues what an earlier run could not finish.
fn remove_deleted(
    settings: &mut Store<ApplicationSettings>,
    environment: &Environment,
) -> Vec<Removal> {
    let folders = &environment.folders;
    let has_data = |id: &ProfileId| folders.has_data(*id);
    let deleted = &settings.get().deleted_profiles;
    if !deleted.iter().all(has_data) {
        settings.update(|settings| settings.deleted_profiles.retain(has_data));
    }
    let deleted = settings.get().deleted_profiles.iter();
    deleted
        .map(|id| folders.remove_profile(*id, environment.app_entries))
        .collect()
}

/// Temporary profiles count down from here, so they never meet stored ones.
pub(super) const FIRST_TEMPORARY: ProfileId = ProfileId(u32::MAX);
