//! The page with the settings and what it changes.

use meow_ui_protocol::{Appearance, SettingsPlace, UiEvent};

use super::Profile;
use crate::{
    Backdrop, WindowId,
    engine::Engine,
    tabs::{OpenTab, Place},
};

pub(crate) const SETTINGS_PAGE: &str = "meow://settings/";

impl<E: Engine> Profile<E> {
    pub(super) fn open_settings(&mut self, id: WindowId, place: SettingsPlace) {
        self.engine().close_popup(id);
        let category = match place {
            SettingsPlace::Anywhere => "",
            SettingsPlace::Profiles => "#profiles",
            SettingsPlace::NewProfile => "#profiles/new",
            SettingsPlace::Updates => "#updates",
            SettingsPlace::ClearBrowsingData => "#privacy/clear",
        };
        self.open_own_page(id, SETTINGS_PAGE, category);
    }

    /// Shows a page of the browser itself in the tab where it is open, or in a new one. Without a `place` in
    /// the page, it stays where it is.
    pub(super) fn open_own_page(&mut self, id: WindowId, page: &str, place: &str) {
        let Some(window) = self.window(id) else {
            return;
        };
        let address = format!("{page}{place}");
        let mut tabs = window.tabs.all().iter();
        let open = tabs.find(|tab| tab.shown.url.starts_with(page));
        let Some(tab) = open.map(OpenTab::id) else {
            let place = window.tabs.active().map_or(Place::End, Place::After);
            self.open_tab(id, &address, place, true);
            return;
        };
        if !place.is_empty() {
            self.navigate(tab, &address);
        }
        self.activate(tab);
    }

    pub(super) fn set_appearance(&mut self, appearance: Appearance) {
        let settings = &mut self.data.settings;
        let has_other_language = settings.get().appearance.language != appearance.language;
        let has_other_bar =
            settings.get().appearance.layout.bookmark_bar != appearance.layout.bookmark_bar;
        settings.update(|settings| settings.appearance = appearance.clone());
        if has_other_bar {
            self.show_bookmark_bar();
        }
        self.emit_to_all(&UiEvent::AppearanceChanged { appearance });
        let appearance = &self.data.settings.get().appearance;
        self.engine()
            .set_backdrop(self.id(), Backdrop::of(appearance));
        self.data.modules.set_appearance(appearance);
        self.show_appearance_to_modules();
        self.renew_error_pages();
        if has_other_language {
            self.update_all_module_buttons();
            self.show_add_ons();
            self.show_installation();
            self.show_modules();
            self.show_shortcuts();
        }
    }
}
