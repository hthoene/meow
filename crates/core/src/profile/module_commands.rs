//! Commands of modules in context menus.

use meow_module_api::ui::{CommandInvocation, CommandSource};
use meow_ui_protocol::TabId;

use super::Profile;
use crate::{
    Engine,
    engine::{ClickTarget, MenuChoice, MenuEntry},
};

impl<E: Engine> Profile<E> {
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
