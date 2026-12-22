//! Owns all open profiles and decides which one gets what.

use std::{cell::RefCell, rc::Rc};

use meow_module_api::ModuleEntry;
use meow_ui_protocol::{ConnectionPrivacy, Platform, Privacy, UiCommand};
use tracing::{debug, warn};

use crate::{
    ApplicationSettings, Folders, Launch, ProfileId, Store, WindowId,
    engine::{Engine, EngineEvent, EventHandler, WindowEvent},
    launch::RequestedProfile,
    profile::{Profile, ProfileData},
};

/// What stays the same while Meow runs.
#[derive(Debug)]
pub struct Environment {
    pub folders: Folders,
    pub platform: Platform,
    /// Language of the system as a BCP 47 tag.
    pub language: String,
    pub version: &'static str,
    /// The modules that are part of this Meow.
    pub modules: &'static [ModuleEntry],
    /// Whether the engine has a key for Google Safe Browsing.
    pub has_safe_browsing: bool,
}

/// What can already happen while the engine starts.
#[expect(missing_debug_implementations, reason = "it contains settings")]
pub struct Preparation {
    environment: Environment,
    settings: Store<ApplicationSettings>,
    launch: Launch,
    first: ProfileData,
}

impl Preparation {
    /// Opens the settings and starts the modules of the first profile. Only one process may do that
    /// at a time.
    pub fn new(environment: Environment, launch: Launch) -> Self {
        environment.folders.clean_up();
        let settings = Store::<ApplicationSettings>::open(environment.folders.application());
        let first = match existing(launch.profile, settings.get()) {
            Some(RequestedProfile::Temporary) => {
                ProfileData::temporary(FIRST_TEMPORARY, &environment)
            }
            Some(RequestedProfile::Stored(id)) => ProfileData::stored(id, &environment),
            None => ProfileData::stored(settings.get().first_profile(), &environment),
        };
        Self {
            environment,
            settings,
            launch,
            first,
        }
    }

    pub fn settings(&self) -> &ApplicationSettings {
        self.settings.get()
    }
}

/// Temporary profiles count down from here, so they never meet stored ones.
const FIRST_TEMPORARY: ProfileId = ProfileId(u32::MAX);

/// What all profiles use together.
pub(crate) struct Shared<E> {
    pub(crate) engine: E,
    pub(crate) environment: Environment,
    settings: RefCell<Store<ApplicationSettings>>,
}

impl<E> Shared<E> {
    pub(crate) fn connections(&self) -> ConnectionPrivacy {
        self.settings.borrow().get().connections.clone()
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
    next_temporary: ProfileId,
}

impl<E: Engine> Application<E> {
    /// Opens a window as soon as the first profile is ready.
    pub fn start(engine: E, preparation: Preparation) -> Self {
        let Preparation {
            environment,
            settings,
            launch,
            first,
        } = preparation;
        engine.set_connection_privacy(&settings.get().connections);
        let mut application = Self {
            shared: Rc::new(Shared {
                engine,
                environment,
                settings: RefCell::new(settings),
            }),
            profiles: Vec::new(),
            next_temporary: FIRST_TEMPORARY,
        };
        if first.is_temporary() {
            application.next_temporary.0 -= 1;
        }
        application.add(first, launch.addresses);
        application
    }

    fn add(&mut self, data: ProfileData, addresses: Vec<String>) {
        let mut profile = Profile::open(Rc::clone(&self.shared), data);
        profile.open_window(addresses);
        self.profiles.insert(0, profile);
    }

    /// Opens addresses where the user expects them, or only shows what is open.
    fn launch(&mut self, launch: Launch) {
        let requested = existing(launch.profile, self.shared.settings.borrow().get());
        let environment = &self.shared.environment;
        let (position, new) = match requested {
            Some(RequestedProfile::Stored(id)) => (
                self.profiles.iter().position(|profile| profile.id() == id),
                Some(id),
            ),
            Some(RequestedProfile::Temporary) => {
                let mut profiles = self.profiles.iter();
                (profiles.position(Profile::is_temporary), None)
            }
            None => ((!self.profiles.is_empty()).then_some(0), Some(self.first())),
        };
        if let Some(profile) = position.and_then(|position| self.profiles.get_mut(position)) {
            profile.launch(launch.addresses);
        } else if let Some(id) = new {
            let data = ProfileData::stored(id, environment);
            self.add(data, launch.addresses);
        } else {
            let data = ProfileData::temporary(self.next_temporary, environment);
            self.next_temporary.0 -= 1;
            self.add(data, launch.addresses);
        }
    }

    fn first(&self) -> ProfileId {
        self.shared.settings.borrow().get().first_profile()
    }

    fn window_event(&mut self, window: WindowId, event: WindowEvent) {
        let mut profiles = self.profiles.iter();
        let Some(mut position) = profiles.position(|profile| profile.has_window(window)) else {
            return;
        };
        if matches!(event, WindowEvent::Changed(state) if state.focused) {
            self.use_profile(position);
            position = 0;
        }
        let Some(profile) = self.profiles.get_mut(position) else {
            return;
        };
        match event {
            WindowEvent::InterfaceMessage(message) => match serde_json::from_str(&message) {
                Ok(UiCommand::SetPrivacy { privacy }) => self.set_privacy(position, privacy),
                Ok(command) => profile.command(window, command),
                Err(_) => warn!("ignored an unknown message of the interface"),
            },
            event => profile.window_event(window, event),
        }
        self.profiles.retain(|profile| !profile.is_over());
    }

    /// The profile gets links from other programs from now on, and is the first one next time.
    fn use_profile(&mut self, position: usize) {
        let profile = self.profiles.remove(position);
        let id = profile.id();
        let is_temporary = profile.is_temporary();
        self.profiles.insert(0, profile);
        let mut settings = self.shared.settings.borrow_mut();
        if !is_temporary && settings.get().last_profile != id {
            settings.update(|settings| settings.last_profile = id);
        }
    }

    fn set_privacy(&mut self, position: usize, privacy: Privacy) {
        let has_other_connections = privacy.connections != self.shared.connections();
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

/// The requested profile, unless it is not known any more.
fn existing(
    requested: Option<RequestedProfile>,
    settings: &ApplicationSettings,
) -> Option<RequestedProfile> {
    if let Some(RequestedProfile::Stored(id)) = requested
        && !settings.has_profile(id)
    {
        warn!("the requested profile does not exist");
        return None;
    }
    requested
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
                let mut profiles = self.profiles.iter_mut();
                if let Some(profile) = profiles.find(|known| known.id() == profile) {
                    profile.profile_event(event);
                }
            }
            EngineEvent::Relaunched(arguments) => {
                self.launch(Launch::from_arguments(arguments.0));
            }
        }
    }
}

#[cfg(test)]
mod tests;
