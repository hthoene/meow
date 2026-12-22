//! Owns all open profiles and decides which one gets what.

mod chooser;
mod guest;
mod profiles;
mod updates;

use std::{
    cell::{Cell, RefCell},
    mem::take,
    rc::Rc,
    sync::Arc,
};

use meow_module_api::{ModuleEntry, system::Clipboard};
use meow_ui_protocol::{ConnectionPrivacy, Platform, Privacy, Profiles, UiCommand};
use tracing::{debug, warn};

use self::{
    chooser::Chooser,
    guest::is_closed_to_guests,
    updates::{abandons_restart, command_abandons_restart},
};
use crate::{
    AddOnRunner, ApplicationSettings, Clock, FileOpener, Folders, KeyPress, Launch, ProfileId,
    Settings, Store, TabId, UpdateService, WindowId,
    engine::{
        ClickTarget, Engine, EngineEvent, EventHandler, MenuEntry, ProfileEvent, WindowEvent,
    },
    launch::RequestedProfile,
    profile::{Profile, ProfileData},
    removal::Removal,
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
    /// Whether the engine has a key for Google Safe Browsing.
    pub has_safe_browsing: bool,
    pub clock: Clock,
    pub file_opener: &'static dyn FileOpener,
}

impl Environment {
    /// The settings of the profile that was used last. Windows without a stored profile look the same.
    fn last_settings(&self, settings: &ApplicationSettings) -> Settings {
        Store::read(&self.folders.profile(settings.last_profile()).settings())
    }
}

/// What can already happen while the engine starts.
#[expect(missing_debug_implementations, reason = "it contains settings")]
pub struct Preparation {
    environment: Environment,
    settings: Store<ApplicationSettings>,
    launch: Launch,
    /// None if the user has to choose the profile.
    first: Option<ProfileData>,
    /// Profiles that were open before Meow restarted for an update.
    reopened: Vec<ProfileId>,
    removals: Vec<Removal>,
}

impl Preparation {
    /// Opens the settings and starts the modules of the first profile. Only one process may do that
    /// at a time.
    pub fn new(environment: Environment, launch: Launch) -> Self {
        environment.folders.clean_up();
        let mut settings = Store::<ApplicationSettings>::open(environment.folders.application());
        let removals = remove_deleted(&mut settings, &environment.folders);
        let requested = launch.profile;
        let requested = requested.filter(|profile| profile.exists(settings.get()));
        let reopened = take_reopened(&mut settings);
        let first = reopened.first().copied();
        let first = first.or_else(|| settings.get().first_profile());
        let first = requested.or(first.map(RequestedProfile::Stored));
        let first = first.map(|first| match first {
            RequestedProfile::Temporary => {
                let appearance = environment.last_settings(settings.get()).appearance;
                ProfileData::temporary(FIRST_TEMPORARY, appearance, &environment)
            }
            RequestedProfile::Stored(id) => ProfileData::stored(id, &environment),
        });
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
}

/// The profiles that have to open again, because Meow restarted for an update.
fn take_reopened(settings: &mut Store<ApplicationSettings>) -> Vec<ProfileId> {
    if settings.get().reopened_profiles.is_empty() {
        return Vec::new();
    }
    let mut profiles = settings.update(|settings| take(&mut settings.reopened_profiles));
    profiles.retain(|profile| settings.get().has_profile(*profile));
    profiles
}

/// Continues what an earlier run could not finish.
fn remove_deleted(settings: &mut Store<ApplicationSettings>, folders: &Folders) -> Vec<Removal> {
    let has_data = |id: &ProfileId| folders.profile(*id).exists();
    let deleted = &settings.get().deleted_profiles;
    if !deleted.iter().all(has_data) {
        settings.update(|settings| settings.deleted_profiles.retain(has_data));
    }
    let deleted = settings.get().deleted_profiles.iter();
    let removals = deleted.filter_map(|id| folders.profile(*id).remove());
    removals.collect()
}

/// Temporary profiles count down from here, so they never meet stored ones.
const FIRST_TEMPORARY: ProfileId = ProfileId(u32::MAX);

/// What all profiles use together.
pub(crate) struct Shared<E> {
    pub(crate) engine: E,
    pub(crate) environment: Environment,
    settings: RefCell<Store<ApplicationSettings>>,
    update_service: RefCell<Box<dyn UpdateService>>,
    has_guest: Cell<bool>,
}

impl<E> Shared<E> {
    pub(crate) fn connections(&self) -> ConnectionPrivacy {
        self.settings.borrow().get().connections.clone()
    }

    /// All profiles for a window that belongs to `current`, or none for a guest.
    pub(crate) fn profiles(&self, current: Option<ProfileId>) -> Profiles {
        if current.is_none() {
            return Profiles::default();
        }
        let settings = self.settings.borrow();
        let settings = settings.get();
        Profiles {
            current,
            all: settings.profiles.clone(),
            options: settings.profile_options.clone(),
        }
    }
}

/// The running browser. It lives on the UI thread.
#[expect(
    missing_debug_implementations,
    reason = "the content is addresses and titles, which must not be printed"
)]
pub struct Application<E: Engine> {
    shared: Rc<Shared<E>>,
    /// The one that was used last comes first.
    profiles: Vec<Profile<E>>,
    /// Open until the user has chosen the first profile.
    chooser: Option<Chooser<E>>,
    next_temporary: ProfileId,
    /// Deleted profiles whose folders are being removed.
    removals: Vec<Removal>,
    has_started_updates: bool,
    is_restarting: bool,
}

impl<E: Engine> Application<E> {
    /// Opens a window as soon as the first profile is ready.
    pub fn start(
        engine: E,
        preparation: Preparation,
        update_service: Box<dyn UpdateService>,
    ) -> Self {
        let Preparation {
            environment,
            settings,
            launch,
            first,
            reopened,
            removals,
        } = preparation;
        engine.set_connection_privacy(&settings.get().connections);
        let mut application = Self {
            shared: Rc::new(Shared {
                engine,
                environment,
                settings: RefCell::new(settings),
                update_service: RefCell::new(update_service),
                has_guest: Cell::new(false),
            }),
            profiles: Vec::new(),
            chooser: None,
            next_temporary: FIRST_TEMPORARY,
            removals,
            has_started_updates: false,
            is_restarting: false,
        };
        if let Some(first) = first {
            if first.is_temporary() {
                application.next_temporary.0 -= 1;
            }
            application.add(first, launch.addresses);
        } else {
            application.ask(launch.addresses);
        }
        for profile in reopened {
            application.open(RequestedProfile::Stored(profile), Vec::new());
        }
        application
    }

    fn add(&mut self, data: ProfileData, addresses: Vec<String>) {
        let mut profile = Profile::open(Rc::clone(&self.shared), data);
        profile.open_window(addresses);
        self.profiles.insert(0, profile);
        self.notice_guest();
    }

    fn window_event(&mut self, window: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::InterfaceMessage(_)) {
            self.start_updates();
        }
        if abandons_restart(&event) {
            self.set_restart(false);
        }
        if let Some(chooser) = &mut self.chooser
            && chooser.is_window(window)
        {
            let chosen = chooser.window_event(event);
            self.chooser.take_if(|chooser| chooser.is_closed());
            if let Some((id, addresses)) = chosen {
                self.choose(id, addresses);
            }
            return;
        }
        let mut profiles = self.profiles.iter();
        let Some(mut position) = profiles.position(|profile| profile.has_window(window)) else {
            return;
        };
        if matches!(event, WindowEvent::Changed(state) if state.focused) {
            self.use_profile(position);
            position = 0;
        }
        if let WindowEvent::InterfaceMessage(message) = event {
            if let Ok(command) = serde_json::from_str(&message) {
                self.command(position, window, command);
            } else {
                warn!("ignored an unknown message of the interface");
            }
        } else if let Some(profile) = self.profiles.get_mut(position) {
            profile.window_event(window, event);
        }
        self.remove_closed();
    }

    /// Does what concerns more than the profile at `position`, and leaves the rest to it.
    fn command(&mut self, position: usize, window: WindowId, command: UiCommand) {
        if self.is_guest(position) && is_closed_to_guests(&command) {
            warn!("ignored what a guest must not do");
            return;
        }
        if command_abandons_restart(&command) {
            self.set_restart(false);
        }
        match command {
            UiCommand::SetPrivacy { privacy } => self.set_privacy(position, privacy),
            UiCommand::SwitchProfile { id } => {
                // The menu must not take the focus back from the other window.
                self.shared.engine.close_popup(window);
                self.switch_profile(id);
            }
            UiCommand::OpenGuestWindow => {
                self.shared.engine.close_popup(window);
                self.open(RequestedProfile::Temporary, Vec::new());
            }
            UiCommand::CreateProfile { look } => self.create_profile(position, look),
            UiCommand::ChangeProfile { id, look } => self.change_profile(id, look),
            UiCommand::DeleteProfile { id } => self.delete_profile(id),
            UiCommand::SetProfileOptions { options } => self.set_profile_options(options),
            UiCommand::SetUpdateSettings { settings } => self.set_update_settings(settings),
            UiCommand::CheckForUpdate => self.shared.update_service.borrow().check(),
            UiCommand::InstallUpdate => {
                self.shared.engine.close_popup(window);
                self.shared.update_service.borrow().install();
            }
            UiCommand::RestartToUpdate => {
                self.shared.engine.close_popup(window);
                self.restart_to_update(position, window);
            }
            UiCommand::CancelDownloadsAndRestart => {
                self.shared.engine.close_popup(window);
                for profile in &self.profiles {
                    profile.cancel_downloads();
                }
                self.close_to_update();
            }
            command => {
                if let Some(profile) = self.profiles.get_mut(position) {
                    profile.command(window, command);
                }
            }
        }
    }

    /// The profile gets links from other programs from now on, and is the first one next time.
    fn use_profile(&mut self, position: usize) {
        let profile = self.profiles.remove(position);
        let id = profile.id();
        self.profiles.insert(0, profile);
        let mut settings = self.shared.settings.borrow_mut();
        // Not for temporary and deleted ones.
        if settings.get().has_profile(id) && settings.get().last_profile != id {
            settings.update(|settings| settings.last_profile = id);
        }
    }

    fn set_privacy(&mut self, position: usize, privacy: Privacy) {
        let has_other_connections =
            !self.is_guest(position) && privacy.connections != self.shared.connections();
        if has_other_connections {
            self.shared
                .engine
                .set_connection_privacy(&privacy.connections);
            let mut settings = self.shared.settings.borrow_mut();
            settings.update(|settings| settings.connections = privacy.connections);
        }
        for (index, profile) in self.profiles.iter_mut().enumerate() {
            if index == position {
                profile.set_privacy(privacy.websites.clone());
            } else if has_other_connections {
                profile.show_privacy();
            }
        }
    }
}

impl<E: Engine> EventHandler for Application<E> {
    fn handle(&mut self, event: EngineEvent) {
        debug!(?event);
        match event {
            EngineEvent::Window { window, event } => self.window_event(window, event),
            EngineEvent::Tab { tab, event } => {
                let mut profiles = self.profiles.iter_mut();
                if let Some(profile) = profiles.find(|profile| profile.window_of(tab).is_some()) {
                    profile.tab_event(tab, event);
                }
            }
            EngineEvent::Profile { profile, event } => {
                if let Some(chooser) = &mut self.chooser
                    && chooser.id() == profile
                {
                    if event == ProfileEvent::Ready {
                        chooser.ready();
                    }
                    return;
                }
                let mut profiles = self.profiles.iter_mut();
                if let Some(profile) = profiles.find(|known| known.id() == profile) {
                    profile.profile_event(event);
                }
            }
            EngineEvent::Woken => self.show_updates(),
            EngineEvent::Relaunched(arguments) => {
                self.set_restart(false);
                self.launch(Launch::from_arguments(arguments.0));
            }
        }
    }

    fn uses_key(&self, window: WindowId, key: KeyPress) -> bool {
        let mut profiles = self.profiles.iter();
        key.is_shortcut() || profiles.any(|profile| profile.uses_key(window, key))
    }

    fn page_menu(&self, tab: TabId, target: &ClickTarget) -> Vec<MenuEntry> {
        let mut menus = self
            .profiles
            .iter()
            .filter_map(|profile| profile.page_menu(tab, target));
        menus.next().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
