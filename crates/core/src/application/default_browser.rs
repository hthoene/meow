//! Meow as the browser for links from other programs. It never asks for that on its own.

use meow_ui_protocol::{DefaultBrowser, UiEvent};

use super::Application;
use crate::{DefaultBrowserService, engine::Engine};

impl<E: Engine + 'static> Application<E> {
    /// Updates do not pass through the installer, so every start does it.
    pub(super) fn offer_browser(&mut self) {
        let service = self.shared.environment.default_browser;
        self.run_in_background(|| service.offer(), |_, ()| {});
    }

    /// Tells all windows what `ask` finds out.
    pub(super) fn ask_for_default_browser(
        &mut self,
        ask: fn(&dyn DefaultBrowserService) -> DefaultBrowser,
    ) {
        let service = self.shared.environment.default_browser;
        self.run_in_background(
            move || ask(service),
            |application, browser| {
                let event = UiEvent::DefaultBrowserChanged { browser };
                let stored = application.profiles.iter();
                for profile in stored.filter(|profile| !profile.is_temporary()) {
                    profile.emit_to_all(&event);
                }
            },
        );
    }
}
