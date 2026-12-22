//! One open profile: its windows, settings, modules and extensions.

mod events;
mod external_extensions;
mod module_buttons;
mod module_commands;
mod module_pages;
mod modules;
mod settings_page;
mod shortcuts;
mod tabs;
mod warnings;

use std::rc::Rc;

use meow_ui_protocol::{
    Appearance, BrowserState, HttpsMode, Privacy, TabId, UiCommand, UiEvent, WebsitePrivacy,
};
use tracing::error;

use self::{external_extensions::ExtensionChanges, warnings::Warnings};
use crate::{
    Environment, Extension, ProfileFolder, ProfileId, Settings, Store, WindowId, address,
    application::Shared,
    engine::{Engine, EngineFolders, NewProfile, WindowContent},
    modules::{Modules, Navigations},
    window::Window,
};

/// What belongs to a profile, whether the engine runs or not. The modules store what is left before
/// a temporary folder disappears, so they come first.
pub(crate) struct ProfileData {
    modules: Modules,
    settings: Store<Settings>,
    folder: ProfileFolder,
    id: ProfileId,
}

impl ProfileData {
    /// Opens a profile that keeps its data.
    pub(crate) fn stored(id: ProfileId, environment: &Environment) -> Self {
        let folder = environment.folders.profile(id);
        let settings = Store::open(folder.settings());
        Self::new(id, folder, settings, environment)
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
        Self::new(id, folder, Store::temporary(settings), environment)
    }

    /// The modules get ready while the engine is still busy.
    fn new(
        id: ProfileId,
        folder: ProfileFolder,
        settings: Store<Settings>,
        environment: &Environment,
    ) -> Self {
        Self {
            modules: Modules::start(environment, &folder.modules(), settings.get()),
            settings,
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
    /// Addresses of the windows that open as soon as the engine is ready, or none if it is.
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
        for window in &mut self.windows {
            window.closing = true;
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
        for addresses in self.requested.take().into_iter().flatten() {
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
            self.open_tab_in(window, address, None, index == 0);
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
            self.open_tab(window, &address, None);
        }
    }

    pub(crate) fn command(&mut self, window: WindowId, command: UiCommand) {
        let engine = &self.shared.engine;
        match command {
            UiCommand::Ready => self.show_everything(window),
            UiCommand::Resized {
                height,
                left,
                right,
            } => self.resize_bars(window, height, left, right),
            UiCommand::NewTab => self.open_empty_tab(window),
            UiCommand::CloseTab { id } => engine.close_tab(id),
            UiCommand::ActivateTab { id } => self.activate(id),
            UiCommand::MoveTab { id, before } => self.move_before(id, before),
            UiCommand::FocusInterface => engine.focus_interface(window),
            UiCommand::Navigate { id, input } => {
                let settings = self.data.settings.get();
                // The engine tries HTTPS first and knows a way on for sites without it.
                let upgrades = settings.privacy.https != HttpsMode::Off;
                let address = address::resolve(&input.0, &settings.search_address, upgrades);
                if let Some(address) = address {
                    engine.navigate(id, &address);
                }
            }
            UiCommand::Back { id } => engine.go_back(id),
            UiCommand::Forward { id } => engine.go_forward(id),
            UiCommand::Reload { id } => engine.reload(id),
            UiCommand::Stop { id } => engine.stop(id),
            UiCommand::OpenSettings { place } => self.open_settings(window, place),
            UiCommand::OpenMenu { .. } | UiCommand::ActivateExtension { .. } => {
                self.open_popup(window, command);
            }
            UiCommand::SetExtensionEnabled { id, enabled } => {
                self.set_extension_enabled(id, enabled);
            }
            UiCommand::RemoveExtension { id } => self.remove_extension(window, &id),
            UiCommand::SetExtensionSettings { settings } => self.set_extension_settings(settings),
            UiCommand::MinimizeWindow => engine.minimize_window(window),
            UiCommand::ToggleMaximizeWindow => engine.toggle_maximize_window(window),
            UiCommand::CloseWindow => self.close_window(window),
            UiCommand::SetAppearance { appearance } => self.set_appearance(appearance),
            UiCommand::SetModuleSetting { .. }
            | UiCommand::ResetModuleSettings { .. }
            | UiCommand::PressModuleButton { .. }
            | UiCommand::ShowModuleButton { .. } => self.module_command(window, command),
            // The application handles these, because they concern other profiles as well.
            UiCommand::SetPrivacy { .. }
            | UiCommand::SwitchProfile { .. }
            | UiCommand::OpenGuestWindow
            | UiCommand::CreateProfile { .. }
            | UiCommand::ChangeProfile { .. }
            | UiCommand::DeleteProfile { .. }
            | UiCommand::SetProfileOptions { .. }
            | UiCommand::SetUpdateSettings { .. }
            | UiCommand::CheckForUpdate
            | UiCommand::InstallUpdate
            | UiCommand::RestartToUpdate => {}
            UiCommand::DescribeWarning { id } => self.describe_warning(window, id),
            UiCommand::LeaveWarning { id } => self.leave_warning(id),
            UiCommand::IgnoreWarning { id } => self.ignore_warning(window, id),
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
            tabs: shown.tabs.all().to_vec(),
            active_tab: shown.tabs.active(),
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

    /// Closes all windows, unless a page keeps its tab open.
    pub(crate) fn close_windows(&mut self) {
        self.requested = None;
        for window in &mut self.windows {
            window.closing = true;
            self.shared.engine.close_window(window.id);
        }
    }

    fn close_window(&mut self, id: WindowId) {
        if let Some(window) = self.window_mut(id) {
            window.closing = true;
            self.engine().close_window(id);
        }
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
        self.shared.engine.close_profile(self.data.id);
    }
}
