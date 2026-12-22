//! The small window in which the user chooses the first profile.
//!
//! It must not show anything of a profile, so it uses a temporary one of its own in the engine.

use std::{rc::Rc, sync::Arc};

use meow_ui_protocol::{ProfileChoice, ProfileId, UiCommand, UiEvent};
use tracing::{error, warn};

use super::Shared;
use crate::{
    Settings, WebHooks, WindowId,
    engine::{Engine, NewProfile, WindowContent, WindowEvent},
};

pub(super) struct Chooser<E: Engine> {
    shared: Rc<Shared<E>>,
    id: ProfileId,
    /// None until the engine is ready.
    window: Option<WindowId>,
    is_shown: bool,
    is_closed: bool,
    /// What opens in the chosen profile.
    addresses: Vec<String>,
}

impl<E: Engine> Chooser<E> {
    pub(super) fn open(shared: Rc<Shared<E>>, id: ProfileId, addresses: Vec<String>) -> Self {
        shared.engine.open_profile(NewProfile {
            id,
            folders: None,
            hooks: Arc::new(WebHooks::default()),
            own_pages: Arc::default(),
        });
        Self {
            shared,
            id,
            window: None,
            is_shown: false,
            is_closed: false,
            addresses,
        }
    }

    pub(super) fn id(&self) -> ProfileId {
        self.id
    }

    pub(super) fn is_window(&self, window: WindowId) -> bool {
        self.window == Some(window)
    }

    pub(super) fn is_closed(&self) -> bool {
        self.is_closed
    }

    pub(super) fn ready(&mut self) {
        let engine = &self.shared.engine;
        engine.set_dark(self.id, self.look().is_dark());
        self.window = Some(engine.open_window(self.id, WindowContent::ProfileChoice));
    }

    /// The user started Meow again instead of choosing.
    pub(super) fn launch(&mut self, addresses: Vec<String>) {
        self.addresses.extend(addresses);
        if let Some(window) = self.window.filter(|_| self.is_shown) {
            self.shared.engine.focus_window(window);
        }
    }

    /// Returns the profile once the user has chosen one, and what to open in it.
    pub(super) fn window_event(&mut self, event: WindowEvent) -> Option<(ProfileId, Vec<String>)> {
        match event {
            WindowEvent::InterfaceMessage(message) => match serde_json::from_str(&message) {
                Ok(UiCommand::Ready) => self.show_choice(),
                // The page is drawn now, so the window never flashes empty.
                Ok(UiCommand::Resized { .. }) if !self.is_shown => {
                    self.is_shown = true;
                    if let Some(window) = self.window {
                        self.shared.engine.show_window(window);
                        self.shared.engine.focus_interface(window);
                    }
                }
                Ok(UiCommand::SwitchProfile { id }) => {
                    return Some((id, std::mem::take(&mut self.addresses)));
                }
                Ok(UiCommand::CloseWindow) => self.close(),
                Ok(_) => {}
                Err(_) => warn!("ignored an unknown message of the interface"),
            },
            WindowEvent::CloseRequested => self.close(),
            WindowEvent::Closed => self.is_closed = true,
            WindowEvent::TabRequested { .. }
            | WindowEvent::PanelMessage { .. }
            | WindowEvent::Shortcut(_)
            | WindowEvent::Changed(_) => {}
        }
        None
    }

    pub(super) fn close(&self) {
        if let Some(window) = self.window {
            self.shared.engine.close_window(window);
        }
    }

    pub(super) fn show_choice(&self) {
        let Some(window) = self.window else { return };
        let (profiles, suggested) = {
            let settings = self.shared.settings.borrow();
            let settings = settings.get();
            (settings.profiles.clone(), settings.last_profile())
        };
        let choice = ProfileChoice {
            profiles,
            suggested,
            appearance: self.look().appearance,
        };
        match serde_json::to_string(&UiEvent::ProfileChoice { choice }) {
            Ok(message) => self.shared.engine.send_to_interface(window, &message),
            Err(cause) => error!(%cause, "cannot encode a message for the interface"),
        }
    }

    /// The window looks like the profile that was used last.
    fn look(&self) -> Settings {
        let settings = self.shared.settings.borrow();
        self.shared.environment.last_settings(settings.get())
    }
}

impl<E: Engine> Drop for Chooser<E> {
    fn drop(&mut self) {
        self.shared.engine.close_profile(self.id);
    }
}
