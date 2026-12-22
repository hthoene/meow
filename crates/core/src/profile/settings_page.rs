//! The page with the settings and what it changes.

use meow_ui_protocol::{Appearance, UiEvent};

use super::Profile;
use crate::{WindowId, engine::Engine};

pub(crate) const SETTINGS_PAGE: &str = "meow://settings/";

impl<E: Engine> Profile<E> {
    pub(super) fn open_settings(&mut self, id: WindowId) {
        let Some(window) = self.window(id) else {
            return;
        };
        let mut tabs = window.tabs.all().iter();
        let open = tabs.find(|tab| tab.url.starts_with(SETTINGS_PAGE));
        match open.map(|tab| tab.id) {
            Some(tab) => self.activate(tab),
            None => self.open_tab(id, SETTINGS_PAGE, window.tabs.active()),
        }
    }

    pub(super) fn set_appearance(&mut self, appearance: Appearance) {
        let settings = &mut self.data.settings;
        let has_other_language = settings.get().appearance.language != appearance.language;
        settings.update(|settings| settings.appearance = appearance.clone());
        self.emit_to_all(&UiEvent::AppearanceChanged { appearance });
        let is_dark = self.data.settings.get().is_dark();
        self.engine().set_dark(self.id(), is_dark);
        if has_other_language {
            self.show_modules();
        }
    }
}
