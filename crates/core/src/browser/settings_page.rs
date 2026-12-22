//! The page with the settings and what it changes.

use meow_ui_protocol::{Appearance, Privacy, UiEvent};

use super::Browser;
use crate::engine::Engine;

pub(super) const SETTINGS_PAGE: &str = "meow://settings/";

impl<E: Engine> Browser<E> {
    pub(super) fn open_settings(&mut self) {
        let open = self
            .tabs
            .all()
            .iter()
            .find(|tab| tab.url.starts_with(SETTINGS_PAGE))
            .map(|tab| tab.id);
        match open {
            Some(tab) => self.activate(tab),
            None => self.open(SETTINGS_PAGE, self.tabs.active()),
        }
    }

    pub(super) fn set_appearance(&mut self, appearance: Appearance) {
        let has_other_language = self.settings.get().appearance.language != appearance.language;
        self.emit(&UiEvent::AppearanceChanged {
            appearance: appearance.clone(),
        });
        self.settings
            .update(|settings| settings.appearance = appearance);
        self.engine.set_dark(self.settings.get().is_dark());
        if has_other_language {
            self.show_modules();
        }
    }

    pub(super) fn set_privacy(&mut self, privacy: Privacy) {
        self.engine.set_privacy(&privacy);
        self.emit(&UiEvent::PrivacyChanged {
            privacy: privacy.clone(),
        });
        self.settings.update(|settings| settings.privacy = privacy);
    }
}
