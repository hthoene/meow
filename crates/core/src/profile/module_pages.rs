//! Pages of modules in tabs, and their panels below the toolbar.

use std::sync::{Arc, mpsc::Sender};

use meow_module_api::ui::SurfaceId;
use meow_ui_protocol::{Anchor, TabId, UiCommand, UiEvent};
use serde_json::json;

use super::Profile;
use crate::{Engine, ModulePlace, WindowId, modules::Task, tabs::Place};

impl<E: Engine> Profile<E> {
    /// What modules ask about the interface itself.
    pub(super) fn run_interface_task(&mut self, task: Task) {
        match task {
            Task::SetColorMode(mode) => {
                let mut appearance = self.appearance().clone();
                appearance.mode = mode;
                self.set_appearance(appearance);
            }
            Task::OpenPage { address, opened } => self.open_module_page(&address, &opened),
            Task::OpenPanel {
                module,
                command,
                window,
                surface,
                opened,
            } => {
                let is_open = self.request_module_panel(window, module, &command, surface);
                // The module may have given up waiting.
                let _ = opened.send(is_open);
            }
            Task::SetMenu {
                module,
                command,
                items,
                kept,
            } => self.data.modules.set_menu(module, command, items, kept),
            Task::CloseSurface(ModulePlace::Tab(tab)) => self.engine().close_tab(tab),
            Task::CloseSurface(ModulePlace::Panel(window)) => self.engine().close_popup(window),
            Task::SendToPages {
                module,
                places,
                message,
                kept,
            } => {
                let kept = Arc::new(kept);
                for place in places {
                    self.engine()
                        .send_to_module_page(place, &module, &message, kept.clone());
                }
            }
            _ => {}
        }
    }

    /// Opens the page of a module in the last window, or switches to the tab that shows it. Without a
    /// window, the module gets no answer and with that an error.
    fn open_module_page(&mut self, address: &str, answer: &Sender<TabId>) {
        let without_query = |address: &str| address.split(['?', '#']).next().map(str::to_owned);
        let page = without_query(address);
        let mut tabs = self.windows.iter().flat_map(|window| window.tabs.all());
        let open = tabs.find(|tab| without_query(&tab.shown.url) == page);
        let open = open.map(|tab| (tab.id(), tab.shown.url != address));
        let id = if let Some((id, is_elsewhere)) = open {
            if is_elsewhere {
                self.navigate(id, address);
            }
            self.activate(id);
            id
        } else if let Some(window) = self.windows.first().map(|window| window.id) {
            self.open_tab(window, address, Place::End, true)
        } else {
            return;
        };
        // The module may have given up waiting. The tab stays.
        let _ = answer.send(id);
    }

    /// Asks the interface where the button of the panel is. Answers whether there is one.
    fn request_module_panel(
        &mut self,
        window: Option<WindowId>,
        module: usize,
        command: &str,
        surface: SurfaceId,
    ) -> bool {
        let (module, _) = self.data.modules.stored_values(module).unwrap_or_default();
        let last = self.windows.first().map(|window| window.id);
        let Some(id) = window.or(last) else {
            return false;
        };
        let Some(window) = self.window_mut(id) else {
            return false;
        };
        let mut buttons = window.buttons.iter();
        if !buttons.any(|button| button.module == module && button.command == command) {
            return false;
        }
        window.requested_panel = Some(surface);
        self.emit(
            id,
            &UiEvent::ModulePanelRequested {
                module,
                command: command.to_owned(),
            },
        );
        true
    }

    /// Opens the panel that belongs to a button, if it has one that Meow can show.
    pub(super) fn open_module_panel(
        &mut self,
        id: WindowId,
        module: usize,
        command: &str,
        anchor: Anchor,
    ) -> bool {
        let Some((panel, address)) = self.data.modules.panel_of(module, command) else {
            return false;
        };
        let requested = self
            .window_mut(id)
            .and_then(|window| window.requested_panel.take());
        self.data
            .modules
            .open_surface(ModulePlace::Panel(id), module, &panel, requested);
        self.engine().open_panel(id, &address, anchor);
        true
    }

    /// A menu or the popup of an extension takes the place of the panel.
    pub(super) fn open_popup(&self, window: WindowId, command: UiCommand) {
        self.data.modules.forget_surface(ModulePlace::Panel(window));
        match command {
            UiCommand::OpenMenu { menu, anchor } => self.engine().open_menu(window, menu, anchor),
            UiCommand::ActivateExtension { id, anchor } => {
                self.engine().open_extension_popup(window, &id, anchor);
            }
            _ => {}
        }
    }

    pub(super) fn show_appearance_to_modules(&self) {
        let message = json!({ "appearance": self.appearance() }).to_string();
        for (place, module) in self.data.modules.surfaces() {
            self.engine()
                .send_to_module_page(place, &module, &message, Arc::default());
        }
    }
}
