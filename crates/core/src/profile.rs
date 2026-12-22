//! One open profile: its windows, settings, modules and extensions.

mod commands;
mod events;
mod external_extensions;
mod module_buttons;
mod module_commands;
mod module_pages;
mod modules;
mod session;
mod settings_page;
mod shortcuts;
mod tab_menu;
mod tabs;
mod warnings;

use std::rc::Rc;

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{Appearance, BrowserState, Privacy, TabId, UiEvent, WebsitePrivacy};
use tracing::error;

use self::{
    external_extensions::ExtensionChanges,
    session::{Memory, Saved},
    warnings::Warnings,
};
use crate::{
    Environment, Extension, ProfileFolder, ProfileId, Settings, Store, WindowId,
    application::Shared,
    engine::{Engine, EngineFolders, NewProfile, WindowContent},
    modules::{Modules, Navigations},
    tabs::Place,
    window::Window,
};

/// What belongs to a profile, whether the engine runs or not. The modules store what is left before
/// a temporary folder disappears, so they come first.
pub(crate) struct ProfileData {
    modules: Modules,
    settings: Store<Settings>,
    saved: Saved,
    folder: ProfileFolder,
    id: ProfileId,
}

impl ProfileData {
    /// Opens a profile that keeps its data.
    pub(crate) fn stored(id: ProfileId, environment: &Environment) -> Self {
        let folder = environment.folders.profile(id);
        let settings = Store::open(folder.settings());
        let saved = Saved::load(&folder);
        Self::new(id, folder, settings, saved, environment)
    }

    /// Creates an empty profile for a guest, which forgets everything in the end.
    pub(crate) fn temporary(
        id: ProfileId,
        appearance: Appearance,
        environment: &Environment,
    ) -> Self {
        let folder = environment.folders.temporary_profile(id);
        let settings = Settings {
            appearance,
            ..Settings::default()
        };
        let settings = Store::temporary(settings);
        Self::new(id, folder, settings, Saved::Nothing, environment)
    }

    /// The modules get ready while the engine is still busy.
    fn new(
        id: ProfileId,
        folder: ProfileFolder,
        settings: Store<Settings>,
        saved: Saved,
        environment: &Environment,
    ) -> Self {
        Self {
            modules: Modules::start(environment, &folder.modules(), settings.get()),
            settings,
            saved,
            folder,
            id,
        }
    }

    pub(crate) fn is_temporary(&self) -> bool {
        self.folder.is_temporary()
    }

    pub(crate) fn set_appearance(&mut self, appearance: Appearance) {
        self.settings
            .update(|settings| settings.appearance = appearance);
    }
}

pub(crate) struct Profile<E: Engine> {
    shared: Rc<Shared<E>>,
    data: ProfileData,
    navigations: Navigations,
    extensions: Vec<Extension>,
    extension_changes: ExtensionChanges,
    warnings: Warnings,
    /// The one that was used last comes first.
    windows: Vec<Window>,
    memory: Memory,
    /// The last [`OpenTab::key`](crate::tabs::OpenTab::key).
    last_key: u64,
    /// Addresses of the windows that open as soon as the engine is ready, or none if it is. The
    /// first one also gets the tabs of the last time.
    requested: Option<Vec<Vec<String>>>,
    is_deleted: bool,
}

impl<E: Engine> Profile<E> {
    pub(crate) fn open(shared: Rc<Shared<E>>, data: ProfileData) -> Self {
        let folder = &data.folder;
        shared.engine.open_profile(NewProfile {
            id: data.id,
            folders: folder.engine().map(|engine| EngineFolders {
                data: engine.to_owned(),
                own: folder.own().to_owned(),
            }),
            hooks: data.modules.hooks(),
            own_pages: data.modules.own_pages(),
        });
        Self {
            shared,
            data,
            navigations: Navigations::default(),
            extensions: Vec::new(),
            extension_changes: ExtensionChanges::default(),
            warnings: Warnings::default(),
            windows: Vec::new(),
            memory: Memory::default(),
            last_key: 0,
            requested: Some(Vec::new()),
            is_deleted: false,
        }
    }

    pub(crate) fn id(&self) -> ProfileId {
        self.data.id
    }

    pub(crate) fn is_temporary(&self) -> bool {
        self.data.is_temporary()
    }

    fn stored_id(&self) -> Option<ProfileId> {
        (!self.is_temporary()).then(|| self.id())
    }

    pub(crate) fn appearance(&self) -> &Appearance {
        &self.data.settings.get().appearance
    }

    /// Whether the user deleted the profile while it was open. Its windows are about to close.
    pub(crate) fn is_deleted(&self) -> bool {
        self.is_deleted
    }

    /// Closes all windows. The data can be removed once they are gone.
    pub(crate) fn delete(&mut self) {
        self.is_deleted = true;
        self.requested = None;
        for window in &self.windows {
            self.shared.engine.discard_window(window.id);
        }
    }

    /// Whether the last window has closed.
    pub(crate) fn is_over(&self) -> bool {
        self.requested.is_none() && self.windows.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn keep_window_without_tabs(&mut self) {
        let settings = &mut self.data.settings;
        settings.update(|settings| settings.close_window_with_last_tab = false);
    }

    fn now(&self) -> Timestamp {
        (self.shared.environment.clock)()
    }

    fn engine(&self) -> &E {
        &self.shared.engine
    }

    pub(crate) fn has_window(&self, id: WindowId) -> bool {
        self.window(id).is_some()
    }

    fn window(&self, id: WindowId) -> Option<&Window> {
        self.windows.iter().find(|window| window.id == id)
    }

    fn window_mut(&mut self, id: WindowId) -> Option<&mut Window> {
        self.windows.iter_mut().find(|window| window.id == id)
    }

    /// The window that shows this tab.
    pub(crate) fn window_of(&self, tab: TabId) -> Option<WindowId> {
        let mut windows = self.windows.iter();
        let window = windows.find(|window| window.tabs.get(tab).is_some())?;
        Some(window.id)
    }

    /// Prepares everything that has to happen before the first page.
    fn begin(&mut self) {
        let settings = self.data.settings.get();
        self.engine().set_dark(self.id(), settings.is_dark());
        self.engine()
            .set_website_privacy(self.id(), &settings.privacy);
        self.connect_modules();
        let mut requested = self.requested.take().into_iter().flatten();
        if let Some(addresses) = requested.next() {
            self.open_first_window(&addresses);
        }
        for addresses in requested {
            self.open_window(addresses);
        }
    }

    /// Opens the addresses in a new window, or an empty tab. The first one is active. The window
    /// appears as soon as the interface is ready.
    pub(crate) fn open_window(&mut self, addresses: Vec<String>) {
        if let Some(requested) = &mut self.requested {
            requested.push(addresses);
            return;
        }
        let window = self.engine().open_window(self.id(), WindowContent::Browser);
        self.windows.insert(0, Window::new(window));
        if addresses.is_empty() {
            self.open_new_tab_page(window);
        }
        for (index, address) in addresses.iter().enumerate() {
            self.open_tab(window, address, Place::End, index == 0);
        }
    }

    /// Opens addresses from another program in the last window, or only brings it to the front.
    pub(crate) fn launch(&mut self, addresses: Vec<String>) {
        let Some(window) = self.windows.first() else {
            if !addresses.is_empty() {
                self.open_window(addresses);
            }
            return;
        };
        let (window, is_shown) = (window.id, window.shown);
        if is_shown {
            self.engine().focus_window(window);
        }
        for address in addresses {
            self.open_tab(window, &address, Place::End, true);
        }
    }

    fn show_everything(&self, window: WindowId) {
        let Some(shown) = self.window(window) else {
            return;
        };
        let settings = self.data.settings.get();
        let state = BrowserState {
            platform: self.shared.environment.platform,
            window: shown.state,
            tabs: shown
                .tabs
                .all()
                .iter()
                .map(|tab| tab.shown.clone())
                .collect(),
            active_tab: shown.tabs.active(),
            tab_settings: settings.tabs.clone(),
            extensions: self.extension_actions(),
            external_extensions: self.external_extensions(),
            extension_settings: settings.extensions.clone(),
            appearance: settings.appearance.clone(),
            module_buttons: shown.buttons.clone(),
            modules: self.describe_modules(),
            privacy: self.privacy(),
            profiles: self.shared.profiles(self.stored_id()),
            updates: self.shared.updates(),
            has_safe_browsing: self.shared.environment.has_safe_browsing,
        };
        self.emit(
            window,
            &UiEvent::Snapshot {
                state: Box::new(state),
            },
        );
    }

    fn privacy(&self) -> Privacy {
        Privacy {
            websites: self.data.settings.get().privacy.clone(),
            connections: self.shared.connections(),
        }
    }

    pub(crate) fn set_privacy(&mut self, privacy: WebsitePrivacy) {
        self.engine().set_website_privacy(self.id(), &privacy);
        self.data
            .settings
            .update(|settings| settings.privacy = privacy);
        self.show_privacy();
    }

    pub(crate) fn show_privacy(&self) {
        let privacy = self.privacy();
        self.emit_to_all(&UiEvent::PrivacyChanged { privacy });
    }

    pub(crate) fn show_profiles(&self) {
        let profiles = self.shared.profiles(self.stored_id());
        self.emit_to_all(&UiEvent::ProfilesChanged { profiles });
    }

    pub(crate) fn show_updates(&self) {
        let updates = self.shared.updates();
        self.emit_to_all(&UiEvent::UpdatesChanged { updates });
    }

    fn emit(&self, window: WindowId, event: &UiEvent) {
        self.send(&[window], event);
    }

    fn emit_to_all(&self, event: &UiEvent) {
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        self.send(&windows, event);
    }

    fn send(&self, windows: &[WindowId], event: &UiEvent) {
        match serde_json::to_string(event) {
            Ok(message) => {
                for window in windows {
                    self.engine().send_to_interface(*window, &message);
                }
            }
            Err(cause) => error!(%cause, "cannot encode a message for the interface"),
        }
    }
}

impl<E: Engine> Drop for Profile<E> {
    fn drop(&mut self) {
        self.save_tabs();
        self.shared.engine.close_profile(self.data.id);
    }
}
