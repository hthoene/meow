//! Passes what the engine reports and asks on to the profile that it is about.

use meow_ui_protocol::BrowserAction;
use tracing::debug;

use super::{Application, private_windows::private_link_title};
use crate::{
    KeyPress, KeyUse, Launch, TabId, WindowId,
    engine::{ClickTarget, Engine, EngineEvent, EventHandler, MenuEntry},
};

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

    fn leaves_account(&self, tab: TabId, page: &str, address: &str) -> bool {
        let mut profiles = self.profiles.iter();
        profiles.any(|profile| profile.leaves_account(tab, page, address))
    }

    fn window_for_tabs(&mut self, opener: TabId) -> Option<WindowId> {
        let mut profiles = self.profiles.iter_mut();
        profiles.find_map(|profile| profile.window_for_tabs(opener))
    }
}
