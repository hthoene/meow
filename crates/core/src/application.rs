//! Owns all open profiles and decides which one gets what.

mod background;
mod chooser;
mod conversion;
mod default_browser;
mod passwords;
mod preparation;
mod private_windows;
mod profiles;
mod recovery;
mod updates;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use meow_ui_protocol::{
    BrowserAction, ConnectionPrivacy, MainMenuEntry, Privacy, Profiles, UiCommand,
};
use tracing::{debug, warn};
use zeroize::Zeroizing;

pub use self::preparation::{Environment, Preparation};
use self::{
    background::Background,
    chooser::{Answer, Chooser},
    conversion::Conversion,
    preparation::{FIRST_TEMPORARY, First},
    private_windows::{
        is_action_closed_to_private_windows, is_closed_to_private_windows, private_link_title,
    },
    updates::{abandons_restart, command_abandons_restart},
};
use crate::{
    ApplicationSettings, KeyPress, KeyUse, Launch, ProfileId, Store, TabId, UpdateService,
    WindowId,
    engine::{
        ClickTarget, Engine, EngineEvent, EventHandler, MenuEntry, PagePlace, ProfileEvent,
        WindowEvent,
    },
    launch::RequestedProfile,
    profile::{Profile, ProfileData},
    removal::Removal,
};

/// What all profiles use together.
pub(crate) struct Shared<E> {
    pub(crate) engine: E,
    pub(crate) environment: Environment,
    settings: RefCell<Store<ApplicationSettings>>,
    update_service: RefCell<Box<dyn UpdateService>>,
    has_private_window: Cell<bool>,
}

impl<E: Engine> Shared<E> {
    pub(crate) fn connections(&self) -> ConnectionPrivacy {
        self.settings.borrow().get().connections.clone()
    }

    /// All profiles for a window that belongs to `current`, or none for a private one.
    pub(crate) fn profiles(&self, current: Option<ProfileId>) -> Profiles {
        if current.is_none() {
            return Profiles::default();
        }
        let settings = self.settings.borrow();
        let settings = settings.get();
        let folders = &self.environment.folders;
        let ids = settings.profiles.iter().map(|profile| profile.id);
        Profiles {
            current,
            all: settings.profiles.clone(),
            needs_restart: ids.clone().find(|id| self.needs_restart(*id)),
            exposed: ids
                .clone()
                .filter(|id| folders.protected(*id).has_readable_rest())
                .collect(),
            protected: ids.filter(|id| folders.protected(*id).exists()).collect(),
            can_protect: self.engine.can_protect_profiles(),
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
    /// The small window for questions about profiles.
    chooser: Option<Chooser<E>>,
    /// The profile that is being encrypted or made readable.
    conversion: Option<Conversion>,
    background: Background<E>,
    next_temporary: ProfileId,
    /// Deleted profiles whose folders are being removed.
    removals: Vec<Removal>,
    has_started_updates: bool,
    is_restarting: bool,
}

impl<E: Engine + 'static> Application<E> {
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
                has_private_window: Cell::new(false),
            }),
            profiles: Vec::new(),
            chooser: None,
            conversion: None,
            background: Background::default(),
            next_temporary: FIRST_TEMPORARY,
            removals,
            has_started_updates: false,
            is_restarting: false,
        };
        match first {
            First::Profile(first) => {
                if first.is_temporary() {
                    application.next_temporary.0 -= 1;
                }
                application.add(*first, launch.addresses);
            }
            First::Unprotected(protection) => {
                let reopens = reopened.contains(&protection.profile);
                application.begin_with_protection(protection, reopens);
            }
            First::Waiting(id) => {
                application.open(RequestedProfile::Stored(id), launch.addresses);
            }
            First::Ask => application.ask(launch.addresses),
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
        self.notice_private_window();
    }

    fn window_event(&mut self, window: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::InterfaceMessage(_)) {
            self.start_updates();
        }
        if abandons_restart(&event) {
            self.set_restart(None);
        }
        if let Some(chooser) = &mut self.chooser
            && chooser.is_window(window)
        {
            let answer = chooser.window_event(event);
            self.chooser.take_if(|chooser| chooser.is_closed());
            match answer {
                Some(Answer::Profile(id, addresses)) => self.choose(id, addresses),
                Some(Answer::Password(id, password)) => self.unlock(id, password),
                Some(Answer::Recover(id)) => self.recover(id),
                Some(Answer::Delete(id)) => self.delete_locked(id),
                None => {}
            }
            return;
        }
        let mut profiles = self.profiles.iter();
        let Some(mut position) = profiles.position(|profile| profile.has_window(window)) else {
            return;
        };
        if abandons_restart(&event) {
            self.abandon_conversion(position);
        }
        if matches!(event, WindowEvent::Changed(state) if state.focused) {
            self.use_profile(position);
            position = 0;
        }
        if let WindowEvent::InterfaceMessage(message) = event {
            // It may contain a password.
            let message = Zeroizing::new(message);
            if let Ok(command) = serde_json::from_str(&message) {
                self.command(position, window, command);
            } else {
                warn!("ignored an unknown message of the interface");
            }
            return self.remove_closed();
        }
        let action = match (&event, self.profiles.get(position)) {
            (WindowEvent::Shortcut { key, .. }, Some(profile)) => profile.action(window, *key),
            _ => None,
        };
        if action == Some(BrowserAction::PrivateWindow) {
            self.open_private_page(String::new());
        } else if let Some(address) = private_page(&event) {
            self.open_private_page(address);
        } else if self.is_private(position)
            && action.is_some_and(is_action_closed_to_private_windows)
        {
            debug!("ignored a shortcut that private windows do not have");
        } else if let Some(profile) = self.profiles.get_mut(position) {
            profile.window_event(window, event);
        }
        self.remove_closed();
    }

    fn profile_event(&mut self, id: ProfileId, event: ProfileEvent) {
        if let Some(chooser) = &mut self.chooser
            && chooser.id() == id
        {
            match event {
                ProfileEvent::Ready => chooser.ready(),
                ProfileEvent::Reminded(_) => chooser.show_progress(),
                _ => {}
            }
            self.chooser.take_if(|chooser| chooser.is_closed());
        } else if let ProfileEvent::Released { is_in_use } = event {
            self.convert(id, !is_in_use);
        } else if let ProfileEvent::PageRequested {
            address,
            place: PagePlace::PrivateWindow,
        } = event
        {
            self.open_private_page(address);
        } else if let Some(profile) = self.profiles.iter_mut().find(|known| known.id() == id) {
            profile.profile_event(event);
        }
    }

    /// Does what concerns more than the profile at `position`, and leaves the rest to it.
    fn command(&mut self, position: usize, window: WindowId, command: UiCommand) {
        if self.is_private(position) && is_closed_to_private_windows(&command) {
            warn!("ignored what a private window must not do");
            return;
        }
        if command_abandons_restart(&command) {
            self.set_restart(None);
            self.abandon_conversion(position);
        }
        match command {
            UiCommand::SetPrivacy { privacy } => self.set_privacy(position, privacy),
            UiCommand::SwitchProfile { id } => {
                // The menu must not take the focus back from the other window.
                self.shared.engine.close_popup(window);
                self.switch_profile(id);
            }
            UiCommand::OpenPrivateWindow => {
                self.shared.engine.close_popup(window);
                self.open(RequestedProfile::Temporary, Vec::new());
            }
            UiCommand::ChooseMainMenuEntry {
                entry: MainMenuEntry::PrivateWindow,
            } => {
                self.shared.engine.close_popup(window);
                self.open_private_page(String::new());
            }
            UiCommand::CreateProfile { look, password } => {
                self.create_profile(position, window, look, password);
            }
            UiCommand::ProtectProfile { id, password } => self.protect(window, id, password),
            UiCommand::ChangePassword { id, current, new } => {
                self.change_password(window, id, current, new);
            }
            UiCommand::UnprotectProfile { id, current } => self.unprotect(window, id, current),
            UiCommand::ChangeProfile { id, look } => self.change_profile(id, look),
            UiCommand::DeleteProfile { id } => self.delete_profile(id),
            UiCommand::SetProfileOptions { options } => self.set_profile_options(options),
            command @ (UiCommand::SetUpdateSettings { .. }
            | UiCommand::CheckForUpdate
            | UiCommand::InstallUpdate
            | UiCommand::RestartToUpdate
            | UiCommand::CancelDownloadsAndRestart) => {
                self.update_command(position, window, command);
            }
            UiCommand::Shortcuts { command } => self.shortcut_command(position, window, command),
            UiCommand::CheckDefaultBrowser => {
                self.ask_for_default_browser(|system| system.status());
            }
            UiCommand::BecomeDefaultBrowser => {
                self.ask_for_default_browser(|system| system.choose());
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
            !self.is_private(position) && privacy.connections != self.shared.connections();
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

/// The address that this event wants to open without leaving a trace, empty for none in particular.
fn private_page(event: &WindowEvent) -> Option<String> {
    match event {
        WindowEvent::PageRequested {
            address,
            place: PagePlace::PrivateWindow,
        } => Some(address.clone()),
        _ => None,
    }
}

impl<E: Engine + 'static> EventHandler for Application<E> {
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
                self.profile_event(profile, event);
            }
            EngineEvent::Woken => {
                self.finish_background();
                self.show_updates();
            }
            EngineEvent::Relaunched(arguments) => {
                self.set_restart(None);
                self.launch(Launch::from_arguments(arguments));
            }
        }
    }

    fn key_use(&self, window: WindowId, key: KeyPress) -> KeyUse {
        let mut profiles = self.profiles.iter();
        let profile = profiles.find(|profile| profile.has_window(window));
        profile.map_or_else(
            || KeyUse::usual(key, self.shared.environment.platform),
            |profile| profile.key_use(window, key),
        )
    }

    fn key_of(&self, tab: TabId, action: BrowserAction) -> Option<KeyPress> {
        let mut profiles = self.profiles.iter();
        let profile = profiles.find(|profile| profile.window_of(tab).is_some())?;
        profile.key_of(action)
    }

    fn page_menu(&self, tab: TabId, target: &ClickTarget) -> Vec<MenuEntry> {
        let mut menus = self
            .profiles
            .iter()
            .filter_map(|profile| profile.page_menu(tab, target));
        menus.next().unwrap_or_default()
    }

    fn search_title(&self, tab: TabId, selection: &str) -> Option<String> {
        let mut profiles = self.profiles.iter();
        let profile = profiles.find(|profile| profile.window_of(tab).is_some())?;
        Some(profile.search_title(selection))
    }

    /// A private window needs no other place for it.
    fn private_link_title(&self, tab: TabId) -> Option<&'static str> {
        let mut profiles = self.profiles.iter();
        let profile = profiles.find(|profile| profile.window_of(tab).is_some())?;
        (!profile.is_temporary()).then(|| private_link_title(&profile.language()))
    }
}

#[cfg(test)]
mod tests;
