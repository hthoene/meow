//! The buttons of modules in the toolbar of each window.

use meow_module_api::{
    Event,
    ui::{CommandInvocation, CommandSource, CommandState},
};
use meow_ui_protocol::{Anchor, TabId, UiEvent};

use super::Profile;
use crate::{
    Engine, Kept, WindowId,
    modules::{to_module, window_to_module},
};

impl<E: Engine> Profile<E> {
    /// The tab may have closed since the module knew it.
    pub(super) fn change_command_state(
        &mut self,
        module: usize,
        command: String,
        tab: Option<TabId>,
        state: Option<(CommandState, Kept)>,
    ) {
        if tab.is_none_or(|tab| self.window_of(tab).is_some()) {
            self.data
                .modules
                .set_command_state(module, command, tab, state);
        }
    }

    pub(super) fn update_all_module_buttons(&mut self) {
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        for window in windows {
            self.update_module_buttons(window);
        }
    }

    /// Tells the interface about the buttons for the visible tab if they changed.
    pub(super) fn update_module_buttons(&mut self, id: WindowId) {
        let Some(window) = self.windows.iter_mut().find(|window| window.id == id) else {
            return;
        };
        let choices = &self.data.settings.get().module_buttons;
        let buttons = self.data.modules.buttons(window.tabs.active(), choices);
        if window.buttons != buttons {
            window.buttons.clone_from(&buttons);
            self.emit(id, &UiEvent::ModuleButtonsChanged { buttons });
        }
    }

    pub(super) fn press_module_button(
        &mut self,
        id: WindowId,
        module: &str,
        command: &str,
        anchor: Anchor,
    ) {
        let Some(module) = self.data.modules.find(module) else {
            return;
        };
        if self.data.modules.find_button(module, command).is_none() {
            return;
        }
        if self.open_module_panel(id, module, command, anchor) {
            return;
        }
        let tab = self.window(id).and_then(|window| window.tabs.active());
        let invocation = CommandInvocation::new(command).source(CommandSource::Toolbar);
        self.invoke(id, tab, module, invocation);
    }

    /// Tells a module that the user triggered its command, and where.
    pub(super) fn invoke(
        &self,
        window: WindowId,
        tab: Option<TabId>,
        module: usize,
        invocation: CommandInvocation,
    ) {
        if !self
            .data
            .modules
            .is_enabled(module, &invocation.command, tab)
        {
            return;
        }
        let address = tab.and_then(|tab| Some(self.tab(tab)?.shown.url.clone()));
        let address = address.filter(|address| self.data.modules.may_know(module, address));
        let invocation = invocation
            .window(Some(window_to_module(window)))
            .tab(tab.map(to_module))
            .page_url(address);
        self.data
            .modules
            .send(module, Event::CommandInvoked(invocation));
    }

    pub(super) fn show_module_button(&mut self, module: &str, command: &str, shown: bool) {
        let modules = &self.data.modules;
        let found = modules.find(module);
        if let Some(button) = found.and_then(|index| modules.find_button(index, command)) {
            self.data
                .settings
                .update(|settings| settings.module_buttons.set(module, button, shown));
            self.update_all_module_buttons();
            self.show_modules();
        }
    }
}
