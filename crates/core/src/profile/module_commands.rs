//! Commands of modules in context menus and behind keyboard shortcuts.

use meow_module_api::ui::{CommandInvocation, CommandSource};
use meow_ui_protocol::TabId;

use super::Profile;
use crate::{
    Engine, KeyPress, WindowId,
    engine::{ClickTarget, MenuChoice, MenuEntry},
};

impl<E: Engine> Profile<E> {
    /// A page gets the keys of a command that is switched off for it.
    pub(crate) fn uses_key(&self, window: WindowId, key: KeyPress) -> bool {
        let modules = &self.data.modules;
        let tab = self.window(window).and_then(|window| window.tabs.active());
        modules
            .shortcut(key)
            .is_some_and(|(module, command)| modules.is_enabled(module, command, tab))
    }

    pub(super) fn module_shortcut(&self, window: WindowId, key: KeyPress) {
        if let Some((module, command)) = self.data.modules.shortcut(key) {
            let tab = self.window(window).and_then(|window| window.tabs.active());
            let invocation = CommandInvocation::new(command).source(CommandSource::Shortcut);
            self.invoke(window, tab, module, invocation);
        }
    }

    /// The language of the interface.
    pub(crate) fn language(&self) -> String {
        self.data.modules.language()
    }

    /// None if the tab belongs to another profile.
    pub(crate) fn page_menu(&self, tab: TabId, target: &ClickTarget) -> Option<Vec<MenuEntry>> {
        let page = &self.tab(tab)?.shown.url;
        Some(self.data.modules.page_menu(tab, page, target))
    }

    pub(super) fn choose_from_menu(&self, tab: TabId, choice: MenuChoice, target: ClickTarget) {
        let module = self.data.modules.find(&choice.module);
        if let Some((window, module)) = self.window_of(tab).zip(module) {
            let invocation = CommandInvocation::new(choice.command)
                .source(CommandSource::Menu)
                .argument(choice.argument)
                .link_url(target.link)
                .media_url(target.media)
                .selection(target.selection);
            self.invoke(window, Some(tab), module, invocation);
        }
    }
}
