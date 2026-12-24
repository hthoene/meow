//! One open profile: its windows, settings, modules and extensions.

mod add_ons;
mod bookmarks;
mod commands;
mod dialogs;
mod downloads;
mod empty_page;
mod error_pages;
mod events;
mod external_extensions;
mod find_bar;
mod groups;
mod history;
mod import;
mod main_menu;
mod module_buttons;
mod module_commands;
mod module_pages;
mod modules;
mod open_tabs;
mod page_steps;
mod pinned_tabs;
mod popups;
mod programs;
mod questions;
mod reopening;
mod search;
mod session;
mod settings_page;
mod shortcuts;
mod suggestions;
mod tab_changes;
mod tab_menu;
mod tabs;
mod tidying;
mod transfer;
mod unused;
mod warnings;
mod websites;

use std::rc::Rc;

use meow_files::Files;
use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{Appearance, FindText, Privacy, TabId, UiEvent, WebsitePrivacy};
use tracing::error;

use self::{
    add_ons::ProfileAddOns,
    bookmarks::SavedBookmarks,
    downloads::ProfileDownloads,
    external_extensions::ExtensionChanges,
    history::ProfileHistory,
    import::ProfileImport,
    pinned_tabs::PinnedTabs,
    programs::FoundPrograms,
    questions::Questions,
    session::{Memory, Saved},
    shortcuts::Recording,
    tidying::Tidying,
    transfer::DraggedTab,
    warnings::Warnings,
};
pub(crate) use self::{
    empty_page::{EMPTY_PAGE, PRIVATE_PAGE},
    events::addresses,
    questions::OpenQuestion,
    suggestions::Suggesting,
};
use crate::{
    Backdrop, Environment, Extension, ProfileFolder, ProfileId, Settings, Store, WindowId,
    application::Shared,
    bookmarks::Bookmarks,
    engine::{Engine, NewProfile, WindowContent},
    modules::{Modules, Navigations},
    shortcut::Keymap,
    tabs::Place,
    window::Window,
};

/// What belongs to a profile, whether the engine runs or not. The modules store what is left before
/// a temporary folder disappears, so they come first.
pub(crate) struct ProfileData {
    modules: Modules,
    settings: Store<Settings>,
    keymap: Keymap,
    saved: Saved,
    saved_bookmarks: SavedBookmarks,
    folder: ProfileFolder,
    id: ProfileId,
}

impl ProfileData {
    /// Opens a profile that keeps its data.
    pub(crate) fn stored(id: ProfileId, environment: &Environment) -> Self {
        Self::open(id, environment.folders.profile(id), environment)
    }

    /// Opens one with a password, whose files are open.
    pub(crate) fn unlocked(id: ProfileId, files: Files, environment: &Environment) -> Self {
        let folder = environment.folders.unlocked_profile(id, files);
        Self::open(id, folder, environment)
    }

    fn open(id: ProfileId, folder: ProfileFolder, environment: &Environment) -> Self {
        let settings = Store::open(folder.settings());
        let saved = (Saved::load(&folder), SavedBookmarks::load(&folder));
        Self::new(id, folder, settings, saved, environment)
    }

    /// Creates an empty profile for private windows, which forgets everything in the end. It looks like the one with
    /// the settings `last`.
    pub(crate) fn temporary(id: ProfileId, last: &Settings, environment: &Environment) -> Self {
        let folder = environment.folders.temporary_profile(id);
        let settings = Store::temporary(Settings::for_private_windows(last));
        let saved = (Saved::Nothing, SavedBookmarks::Nothing);
        Self::new(id, folder, settings, saved, environment)
    }

    /// The modules get ready while the engine is still busy.
    fn new(
        id: ProfileId,
        folder: ProfileFolder,
        settings: Store<Settings>,
        (saved, saved_bookmarks): (Saved, SavedBookmarks),
        environment: &Environment,
    ) -> Self {
        let modules = Modules::start(environment, &folder, settings.get());
        Self {
            keymap: shortcuts::keymap(environment.platform, settings.get(), &modules),
            modules,
            settings,
            saved,
            saved_bookmarks,
            folder,
            id,
        }
    }

    pub(crate) fn id(&self) -> ProfileId {
        self.id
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
    downloads: ProfileDownloads,
    bookmarks: Bookmarks,
    history: ProfileHistory,
    import: ProfileImport,
    add_ons: ProfileAddOns,
    found_programs: FoundPrograms,
    questions: Questions,
    /// The one that was used last comes first.
    windows: Vec<Window>,
    memory: Memory,
    pinned_tabs: PinnedTabs,
    tidying: Tidying,
    /// The tab that the user drags outside of its bar.
    dragged: Option<DraggedTab>,
    recording: Option<Recording>,
    /// What the user looked for last, in any tab.
    last_search: FindText,
    /// The number of the last question to a search engine.
    last_suggestion_request: u64,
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
            folders: folder.engine(),
            hooks: data.modules.hooks(),
            own_pages: data.modules.own_pages(),
        });
        let add_ons = ProfileAddOns::new(&data.folder);
        Self {
            shared,
            data,
            add_ons,
            navigations: Navigations::default(),
            extensions: Vec::new(),
            extension_changes: ExtensionChanges::default(),
            warnings: Warnings::default(),
            downloads: ProfileDownloads::default(),
            bookmarks: Bookmarks::default(),
            history: ProfileHistory::default(),
            import: ProfileImport::default(),
            found_programs: FoundPrograms::default(),
            questions: Questions::default(),
            windows: Vec::new(),
            memory: Memory::default(),
            pinned_tabs: PinnedTabs::default(),
            tidying: Tidying::default(),
            dragged: None,
            recording: None,
            last_search: FindText::default(),
            last_suggestion_request: 0,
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

    pub(crate) fn settings(&self) -> &Settings {
        self.data.settings.get()
    }

    pub(crate) fn appearance(&self) -> &Appearance {
        &self.settings().appearance
    }

    /// Whether the user deleted the profile while it was open. Its windows are about to close.
    pub(crate) fn is_deleted(&self) -> bool {
        self.is_deleted
    }

    /// Closes all windows. The data can be removed once they are gone.
    pub(crate) fn delete(&mut self) {
        self.cancel_downloads();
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
        self.engine()
            .set_backdrop(self.id(), Backdrop::of(&settings.appearance));
        self.engine()
            .set_website_privacy(self.id(), &settings.privacy);
        self.engine()
            .set_download_settings(self.id(), &settings.downloads);
        self.connect_modules();
        self.bookmarks = self.data.saved_bookmarks.take();
        self.open_history();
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
        let content = WindowContent::Browser;
        let window = self.engine().open_window(self.id(), content, None);
        self.windows.insert(0, Window::new(window));
        if addresses.is_empty() {
            self.open_new_tab_page(window);
        }
        for (index, address) in addresses.iter().enumerate() {
            self.open_tab(window, address, Place::End, index == 0);
        }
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

    pub(crate) fn emit_to_all(&self, event: &UiEvent) {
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
        self.questions.visits.finish();
        self.shared.engine.close_profile(self.data.id);
    }
}
