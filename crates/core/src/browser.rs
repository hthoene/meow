//! Connects the interface, the tabs and the engine.

use std::mem::take;

use meow_ui_protocol::{
    Appearance, BrowserState, HttpsMode, Platform, Privacy, TabId, UiCommand, UiEvent, WindowState,
};
use tracing::{debug, error, warn};

use crate::{
    Extension, NewTab, SettingsStore, address,
    engine::{Engine, EngineEvent, EventHandler, Insets, TabChange},
    shortcut::Shortcut,
    tabs::Tabs,
};

const EMPTY_PAGE: &str = "about:blank";
const SETTINGS_PAGE: &str = "meow://settings/";

/// One browser window with its tabs. It lives on the UI thread.
#[expect(
    missing_debug_implementations,
    reason = "the content is addresses and titles, which must not be printed"
)]
pub struct Browser<E> {
    engine: E,
    settings: SettingsStore,
    platform: Platform,
    tabs: Tabs,
    window: WindowState,
    extensions: Vec<Extension>,
    shown: bool,
    /// Addresses for more tabs until the window is shown, and whether each one becomes active. On
    /// Windows, the interface stays blank if a second tab exists before that.
    waiting: Vec<(String, bool)>,
    /// Whether the user wants the window to close, not only its tabs.
    closing: bool,
}

impl<E: Engine> Browser<E> {
    /// Opens the addresses, or an empty tab. The first one is active. The window appears as soon as
    /// the interface is ready.
    pub fn start(
        engine: E,
        settings: SettingsStore,
        platform: Platform,
        addresses: &[String],
    ) -> Self {
        let mut browser = Self {
            engine,
            settings,
            platform,
            tabs: Tabs::default(),
            window: WindowState {
                maximized: false,
                focused: true,
            },
            extensions: Vec::new(),
            shown: false,
            waiting: Vec::new(),
            closing: false,
        };
        browser.engine.set_dark(browser.settings.get().is_dark());
        browser.engine.set_privacy(&browser.settings.get().privacy);
        match addresses {
            [] => browser.open_new_tab_page(),
            [first, others @ ..] => {
                browser.open(first, None);
                for address in others {
                    browser.open_in(address, None, false);
                }
            }
        }
        browser
    }

    fn command(&mut self, command: UiCommand) {
        match command {
            UiCommand::Ready => self.emit(&UiEvent::Snapshot {
                state: self.state(),
            }),
            UiCommand::Resized {
                height,
                left,
                right,
            } => self.resize_bars(Insets {
                top: height,
                left,
                right,
                bottom: 0.0,
            }),
            UiCommand::NewTab => self.open_empty_tab(),
            UiCommand::CloseTab { id } => self.engine.close_tab(id),
            UiCommand::ActivateTab { id } => self.activate(id),
            UiCommand::MoveTab { id, before } => {
                if let Some(index) = self.tabs.move_before(id, before) {
                    self.report_move(id, index);
                }
            }
            UiCommand::FocusInterface => self.engine.focus_interface(),
            UiCommand::Navigate { id, input } => {
                let settings = self.settings.get();
                // The engine tries HTTPS first and knows a way on for sites without it.
                let upgrades = settings.privacy.https != HttpsMode::Off;
                if let Some(address) =
                    address::resolve(&input.0, &settings.search_address, upgrades)
                {
                    self.engine.navigate(id, &address);
                }
            }
            UiCommand::Back { id } => self.engine.go_back(id),
            UiCommand::Forward { id } => self.engine.go_forward(id),
            UiCommand::Reload { id } => self.engine.reload(id),
            UiCommand::Stop { id } => self.engine.stop(id),
            UiCommand::OpenSettings => self.open_settings(),
            UiCommand::ActivateExtension { id, anchor } => {
                self.engine.open_extension_popup(&id, anchor);
            }
            UiCommand::MinimizeWindow => self.engine.minimize_window(),
            UiCommand::ToggleMaximizeWindow => self.engine.toggle_maximize_window(),
            UiCommand::CloseWindow => self.close_window(),
            UiCommand::SetAppearance { appearance } => self.set_appearance(appearance),
            UiCommand::SetPrivacy { privacy } => self.set_privacy(privacy),
        }
    }

    fn state(&self) -> BrowserState {
        BrowserState {
            platform: self.platform,
            window: self.window,
            tabs: self.tabs.all().to_vec(),
            active_tab: self.tabs.active(),
            extensions: self.extensions.iter().map(Extension::to_action).collect(),
            appearance: self.settings.get().appearance.clone(),
            privacy: self.settings.get().privacy.clone(),
        }
    }

    fn emit(&self, event: &UiEvent) {
        match serde_json::to_string(event) {
            Ok(message) => self.engine.send_to_interface(&message),
            Err(cause) => error!(%cause, "cannot encode a message for the interface"),
        }
    }

    /// The first height arrives once the interface is drawn, so the window never flashes empty.
    fn resize_bars(&mut self, insets: Insets) {
        self.engine.set_page_insets(insets);
        if self.shown {
            return;
        }
        self.shown = true;
        self.engine.show_window();
        if let Some(active) = self.tabs.active() {
            self.engine.show_tab(active);
            self.focus_address_bar_if_empty(active);
        }
        for (address, foreground) in take(&mut self.waiting) {
            self.open_in(&address, None, foreground);
        }
    }

    fn open_empty_tab(&mut self) {
        self.open_new_tab_page();
        self.focus_address_bar();
    }

    fn open_new_tab_page(&mut self) {
        let address = self.settings.get().new_tab_address.clone();
        self.open(&address, None);
    }

    fn open(&mut self, address: &str, opener: Option<TabId>) {
        self.open_in(address, opener, true);
    }

    fn open_in(&mut self, address: &str, opener: Option<TabId>, foreground: bool) {
        if !self.shown && self.tabs.active().is_some() {
            self.waiting.push((address.to_owned(), foreground));
            return;
        }
        let id = self.engine.open_tab(address);
        self.add(id, opener, foreground);
    }

    fn add(&mut self, id: TabId, opener: Option<TabId>, foreground: bool) {
        let index = self.tabs.insert(id, opener);
        if let Some(tab) = self.tabs.get(id).cloned() {
            let index = u32::try_from(index).unwrap_or(u32::MAX);
            self.emit(&UiEvent::TabOpened { tab, index });
        }
        if foreground {
            self.activate(id);
        }
    }

    fn open_settings(&mut self) {
        let open = self
            .tabs
            .all()
            .iter()
            .find(|tab| tab.url == SETTINGS_PAGE)
            .map(|tab| tab.id);
        match open {
            Some(tab) => self.activate(tab),
            None => self.open(SETTINGS_PAGE, self.tabs.active()),
        }
    }

    fn activate(&mut self, id: TabId) {
        if self.tabs.activate(id) {
            self.closing = false;
            self.show_active();
        }
    }

    fn move_active(&mut self, offset: isize) {
        if let Some((id, index)) = self.tabs.move_active(offset) {
            self.report_move(id, index);
        }
    }

    fn report_move(&self, id: TabId, index: usize) {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        self.emit(&UiEvent::TabMoved { id, index });
    }

    fn show_active(&self) {
        let Some(id) = self.tabs.active() else {
            return;
        };
        self.emit(&UiEvent::TabActivated { id });
        if self.shown {
            self.engine.show_tab(id);
        }
    }

    fn close(&mut self, id: TabId) {
        let was_active = self.tabs.active() == Some(id);
        if !self.tabs.remove(id) {
            return;
        }
        self.emit(&UiEvent::TabClosed { id });
        if self.tabs.all().is_empty() {
            if self.closing || self.settings.get().close_window_with_last_tab {
                self.close_window();
            } else {
                self.open_empty_tab();
            }
        } else if was_active {
            self.show_active();
        }
    }

    fn close_window(&mut self) {
        self.closing = true;
        self.engine.close_window();
    }

    fn update_tab(&mut self, id: TabId, change: impl FnOnce(&mut meow_ui_protocol::Tab)) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let before = tab.clone();
        change(tab);
        if *tab != before {
            let tab = tab.clone();
            self.emit(&UiEvent::TabUpdated { tab });
        }
    }

    fn change_tab(&mut self, id: TabId, change: TabChange) {
        // The interface expects no title and address for an empty tab.
        self.update_tab(id, |tab| match change {
            TabChange::Title(_) if tab.url.is_empty() => tab.title.clear(),
            TabChange::Title(title) => tab.title = title,
            TabChange::Address(address) => {
                // Pages without an icon never report that. Within a site the icon mostly stays.
                if address::site(&tab.url) != address::site(&address) {
                    tab.icon = None;
                }
                tab.url = address;
                if tab.url == EMPTY_PAGE {
                    tab.url.clear();
                }
            }
            TabChange::Icon(icon) => tab.icon = icon,
            TabChange::Loading {
                loading,
                can_go_back,
                can_go_forward,
            } => {
                tab.loading = loading;
                tab.can_go_back = can_go_back;
                tab.can_go_forward = can_go_forward;
            }
        });
    }

    fn set_appearance(&mut self, appearance: Appearance) {
        self.emit(&UiEvent::AppearanceChanged {
            appearance: appearance.clone(),
        });
        self.settings
            .update(|settings| settings.appearance = appearance);
        self.engine.set_dark(self.settings.get().is_dark());
    }

    fn set_privacy(&mut self, privacy: Privacy) {
        self.engine.set_privacy(&privacy);
        self.emit(&UiEvent::PrivacyChanged {
            privacy: privacy.clone(),
        });
        self.settings.update(|settings| settings.privacy = privacy);
    }

    fn focus_address_bar_if_empty(&self, id: TabId) {
        if self.tabs.get(id).is_some_and(|tab| tab.url.is_empty()) {
            self.focus_address_bar();
        }
    }

    fn focus_address_bar(&self) {
        self.engine.focus_interface();
        self.emit(&UiEvent::FocusAddressBar);
    }

    fn shortcut(&mut self, shortcut: Shortcut) {
        let active = self.tabs.active();
        let tab_at = |index: usize| self.tabs.all().get(index).map(|tab| tab.id);
        let target = match shortcut {
            Shortcut::NextTab => self.tabs.relative_to_active(1),
            Shortcut::PreviousTab => self.tabs.relative_to_active(-1),
            Shortcut::TabAt(index) => tab_at(index),
            Shortcut::LastTab => self.tabs.all().last().map(|tab| tab.id),
            Shortcut::MoveTabForward => return self.move_active(1),
            Shortcut::MoveTabBack => return self.move_active(-1),
            Shortcut::NewTab => return self.open_empty_tab(),
            Shortcut::FocusAddressBar => return self.focus_address_bar(),
            Shortcut::CloseWindow => return self.close_window(),
            Shortcut::CloseTab => return self.on_active(Engine::close_tab),
            Shortcut::Reload => return self.on_active(Engine::reload),
            Shortcut::Back => return self.on_active(Engine::go_back),
            Shortcut::Forward => return self.on_active(Engine::go_forward),
        };
        if let Some(target) = target.filter(|_| target != active) {
            self.activate(target);
        }
    }

    fn on_active(&self, action: impl FnOnce(&E, TabId)) {
        if let Some(active) = self.tabs.active() {
            action(&self.engine, active);
        }
    }
}

impl<E: Engine> EventHandler for Browser<E> {
    fn handle(&mut self, event: EngineEvent) {
        debug!(?event);
        match event {
            EngineEvent::InterfaceMessage(message) => {
                if let Ok(command) = serde_json::from_str(&message) {
                    self.command(command);
                } else {
                    warn!("ignored an unknown message of the interface");
                }
            }
            EngineEvent::TabOpened(NewTab {
                id,
                opener,
                foreground,
            }) => self.add(id, Some(opener), foreground),
            EngineEvent::TabRequested {
                address,
                foreground,
            } if !address.is_empty() => {
                self.open_in(&address, self.tabs.active(), foreground);
            }
            EngineEvent::TabRequested { .. } => self.open_new_tab_page(),
            EngineEvent::TabClosed(id) => self.close(id),
            EngineEvent::TabChanged { tab, change } => self.change_tab(tab, change),
            EngineEvent::WindowCloseRequested => self.close_window(),
            EngineEvent::WindowChanged(window) => {
                if window != self.window {
                    self.window = window;
                    self.emit(&UiEvent::WindowChanged { window });
                }
            }
            EngineEvent::ExtensionsChanged(extensions) => {
                self.extensions = extensions;
                let extensions = self.extensions.iter().map(Extension::to_action).collect();
                self.emit(&UiEvent::ExtensionsChanged { extensions });
            }
            EngineEvent::Shortcut(key) => {
                if let Some(shortcut) = key.shortcut() {
                    self.shortcut(shortcut);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
