//! What the keyboard shortcuts do, and how the user changes them.

use meow_module_api::ui::{CommandInvocation, CommandSource};
use meow_ui_protocol::{
    BookmarkMenuTopic, BrowserAction, Menu, ShortcutCommand, ShortcutGroup, ShortcutOwner, TabId,
    UiEvent, ZoomStep,
};

use super::Profile;
use crate::{
    Engine, KeyPress, KeyUse, WindowId,
    engine::{EngineTool, FindStep},
    modules::Modules,
    settings::Settings,
    shortcut::{ChangedShortcuts, Keymap},
};

/// The user chooses a new combination for a shortcut in this tab.
pub(super) struct Recording {
    window: WindowId,
    tab: TabId,
    owner: ShortcutOwner,
}

/// The shortcuts of a profile with these modules.
pub(super) fn keymap(platform: crate::Platform, settings: &Settings, modules: &Modules) -> Keymap {
    Keymap::new(platform, &settings.shortcuts, &modules.declared_shortcuts())
}

impl<E: Engine> Profile<E> {
    /// A page gets the keys of a command that is switched off for it.
    pub(crate) fn key_use(&self, window: WindowId, key: KeyPress) -> KeyUse {
        if self.recording(window).is_some() {
            return if key.is_navigation() {
                KeyUse::Free
            } else {
                KeyUse::Meow
            };
        }
        let keymap = &self.data.keymap;
        if let Some(ShortcutOwner::Module { module, command }) = keymap.owner(key) {
            let modules = &self.data.modules;
            let tab = self.window(window).and_then(|window| window.tabs.active());
            let module = modules.find_running(module);
            let is_enabled = module.is_some_and(|module| modules.is_enabled(module, command, tab));
            // Modules do not know the windows of installed websites.
            if !is_enabled || self.is_app_window(window) {
                return KeyUse::Free;
            }
        }
        keymap.key_use(key)
    }

    pub(crate) fn action(&self, window: WindowId, key: KeyPress) -> Option<BrowserAction> {
        let is_pressed = self.recording(window).is_none();
        self.data.keymap.action(key).filter(|_| is_pressed)
    }

    pub(crate) fn key_of(&self, action: BrowserAction) -> Option<KeyPress> {
        self.data.keymap.key_of(action)
    }

    pub(super) fn press(&mut self, window: WindowId, key: KeyPress, is_repeated: bool) {
        let is_tool = self.data.keymap.action(key).and_then(tool).is_some();
        // Nobody wants to open a tool again and again.
        if is_repeated && (is_tool || self.recording(window).is_some()) {
            return;
        }
        if let Some(recording) = self.recording(window) {
            let problem = self.data.keymap.problem(key, &recording.owner);
            let keys = key.to_string();
            self.emit(window, &UiEvent::ShortcutPressed { keys, problem });
            return;
        }
        match self.data.keymap.owner(key).cloned() {
            Some(ShortcutOwner::Browser { action }) => self.run(window, action),
            Some(ShortcutOwner::Module { module, command }) if !self.is_app_window(window) => {
                if let Some(module) = self.data.modules.find_running(&module) {
                    let tab = self.window(window).and_then(|window| window.tabs.active());
                    let invocation =
                        CommandInvocation::new(command).source(CommandSource::Shortcut);
                    self.invoke(window, tab, module, invocation);
                }
            }
            _ => {}
        }
    }

    /// Only while the page of the settings is visible that asked for it.
    fn recording(&self, window: WindowId) -> Option<&Recording> {
        let recording = self.recording.as_ref()?;
        let active = self.window(window)?.tabs.active();
        (recording.window == window && active == Some(recording.tab)).then_some(recording)
    }

    /// The page in this tab is another one, which records nothing.
    pub(super) fn end_recording(&mut self, tab: TabId) {
        self.recording.take_if(|recording| recording.tab == tab);
    }

    pub(crate) fn shortcut_command(&mut self, window: WindowId, command: ShortcutCommand) {
        let mut changed = self.settings().shortcuts.clone();
        match command {
            ShortcutCommand::Record { owner } => {
                let tab = self.window(window).and_then(|window| window.tabs.active());
                let owner = tab.zip(owner);
                self.recording = owner.map(|(tab, owner)| Recording { window, tab, owner });
                return;
            }
            ShortcutCommand::Assign { owner, keys } => {
                if !self.data.keymap.assign(&mut changed, owner, &keys) {
                    return;
                }
            }
            ShortcutCommand::Reset { owner } => changed.reset(&owner),
            ShortcutCommand::ResetAll => changed = ChangedShortcuts::default(),
        }
        self.change_shortcuts(changed);
    }

    pub(crate) fn change_shortcuts(&mut self, changed: ChangedShortcuts) {
        if changed == self.settings().shortcuts {
            return;
        }
        self.data
            .settings
            .update(|settings| settings.shortcuts = changed);
        self.renew_shortcuts();
    }

    /// Has to follow every change of the modules.
    pub(super) fn renew_shortcuts(&mut self) {
        let platform = self.shared.environment.platform;
        self.data.keymap = keymap(platform, self.data.settings.get(), &self.data.modules);
        self.show_shortcuts();
    }

    pub(super) fn show_shortcuts(&self) {
        let groups = self.describe_shortcuts();
        self.emit_to_all(&UiEvent::ShortcutsChanged { groups });
    }

    pub(super) fn describe_shortcuts(&self) -> Vec<ShortcutGroup> {
        let names = |module: &str, command: &str| self.data.modules.command_names(module, command);
        self.data.keymap.describe(names)
    }

    fn run(&mut self, id: WindowId, action: BrowserAction) {
        if self.is_app_window(id) {
            return self.run_in_app(id, action);
        }
        match action {
            BrowserAction::NewTab => self.open_empty_tab(id),
            BrowserAction::NewWindow => self.open_window(Vec::new()),
            // The application opens it, because it belongs to another profile.
            BrowserAction::PrivateWindow => {}
            BrowserAction::CloseWindow => self.request_close(id),
            BrowserAction::ReopenTab => self.reopen_tab(id, None),
            BrowserAction::MoveTabForward => self.move_active(id, 1),
            BrowserAction::MoveTabBack => self.move_active(id, -1),
            BrowserAction::AddressBar => self.focus_address_bar(id),
            BrowserAction::ProfileMenu => self.emit(id, &UiEvent::ProfileMenuRequested),
            BrowserAction::Downloads => self.open_download_menu(id, Menu::Downloads),
            BrowserAction::SaveBookmark => {
                self.request_bookmark_menu(id, BookmarkMenuTopic::VisiblePage);
            }
            BrowserAction::BookmarkBar => self.toggle_bookmark_bar(),
            BrowserAction::History => self.open_history_page(id),
            BrowserAction::ClearBrowsingData => self.ask_what_to_clear(id),
            _ => {
                let active = self.window(id).and_then(|window| window.tabs.active());
                if let Some(target) = self.target(id, action) {
                    if active != Some(target) {
                        self.activate(target);
                    }
                } else if let Some(active) = active {
                    self.run_on_tab(active, action);
                }
            }
        }
    }

    /// Leaves out what is about tabs or the address bar.
    fn run_in_app(&mut self, id: WindowId, action: BrowserAction) {
        match action {
            BrowserAction::NewWindow => self.open_window(Vec::new()),
            BrowserAction::Downloads => self.open_download_menu(id, Menu::Downloads),
            BrowserAction::CloseTab | BrowserAction::CloseWindow => self.request_close(id),
            _ => {
                let active = self.window(id).and_then(|window| window.tabs.active());
                if let Some(active) = active {
                    self.run_on_tab(active, action);
                }
            }
        }
    }

    /// The tab to which a shortcut leads.
    fn target(&self, id: WindowId, action: BrowserAction) -> Option<TabId> {
        let tabs = &self.window(id)?.tabs;
        let position = match action {
            BrowserAction::NextTab => return tabs.relative_to_active(1),
            BrowserAction::PreviousTab => return tabs.relative_to_active(-1),
            BrowserAction::LastTab => return tabs.ids().next_back(),
            BrowserAction::FirstTab => 0,
            BrowserAction::SecondTab => 1,
            BrowserAction::ThirdTab => 2,
            BrowserAction::FourthTab => 3,
            BrowserAction::FifthTab => 4,
            BrowserAction::SixthTab => 5,
            BrowserAction::SeventhTab => 6,
            BrowserAction::EighthTab => 7,
            _ => return None,
        };
        tabs.ids().nth(position)
    }

    fn run_on_tab(&mut self, tab: TabId, action: BrowserAction) {
        let engine = &self.shared.engine;
        match action {
            BrowserAction::CloseTab => self.close_tab(tab),
            BrowserAction::Back => engine.go_back(tab),
            BrowserAction::Forward => engine.go_forward(tab),
            BrowserAction::Reload => engine.reload(tab),
            BrowserAction::FindOnPage => self.request_find(tab, FindStep::Stay),
            BrowserAction::FindNext => self.request_find(tab, FindStep::Next),
            BrowserAction::FindPrevious => self.request_find(tab, FindStep::Previous),
            BrowserAction::ZoomIn => engine.zoom(tab, ZoomStep::Enlarge),
            BrowserAction::ZoomOut => engine.zoom(tab, ZoomStep::Shrink),
            BrowserAction::ResetZoom => engine.zoom(tab, ZoomStep::Reset),
            _ => {
                if let Some(tool) = tool(action) {
                    engine.open_tool(tab, tool);
                }
            }
        }
    }
}

fn tool(action: BrowserAction) -> Option<EngineTool> {
    Some(match action {
        BrowserAction::ReloadCompletely => EngineTool::ReloadCompletely,
        BrowserAction::FullScreen => EngineTool::FullScreen,
        BrowserAction::Print => EngineTool::Print,
        BrowserAction::SavePage => EngineTool::SavePage,
        BrowserAction::OpenFile => EngineTool::OpenFile,
        BrowserAction::PageSource => EngineTool::PageSource,
        BrowserAction::DeveloperTools => EngineTool::DeveloperTools,
        BrowserAction::Console => EngineTool::Console,
        BrowserAction::InspectElement => EngineTool::InspectElement,
        BrowserAction::TaskManager => EngineTool::TaskManager,
        _ => return None,
    })
}
