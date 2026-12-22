//! Commands of modules in the context menu of pages.

use std::collections::HashSet;

use meow_module_api::{
    Manifest,
    contribute::{MenuEntry as Declared, MenuLocation},
    ui::MenuItem,
};
use meow_ui_protocol::TabId;

use super::{Modules, Running, allowance::Kept, web_hooks::matches_any};
use crate::engine::{ClickTarget, MediaKind, MenuAction, MenuChoice, MenuEntry};

impl Modules {
    pub(crate) fn set_menu(
        &mut self,
        module: usize,
        command: String,
        items: Vec<MenuItem>,
        kept: Kept,
    ) {
        if let Some(module) = self.running.get_mut(&module) {
            if items.is_empty() {
                module.menus.remove(&command);
            } else {
                module.menus.insert(command, (items, kept));
            }
        }
    }

    /// What belongs into the menu for this part of a page.
    pub(crate) fn page_menu(&self, tab: TabId, page: &str, target: &ClickTarget) -> Vec<MenuEntry> {
        let modules = self.running.values().filter(|module| !module.has_ended);
        modules
            .flat_map(|module| module.page_menu(tab, page, target))
            .collect()
    }
}

impl Running {
    fn page_menu(&self, tab: TabId, page: &str, target: &ClickTarget) -> Vec<MenuEntry> {
        let manifest = &self.shown;
        let entries = manifest.contributes.menus.iter();
        let mut entries: Vec<_> = entries
            .filter(|entry| target.is_at(entry.location))
            .filter(|entry| entry.matches.is_empty() || matches_any(&entry.matches, page))
            .collect();
        entries.sort_by_key(|entry| &entry.group);
        let mut known = HashSet::new();
        entries.retain(|entry| known.insert(&entry.command));
        let mut group = None;
        let shown = entries.into_iter().filter_map(|entry| {
            let mut shown = self.menu_entry(entry, tab)?;
            shown.has_line_above = group.replace(&entry.group) != Some(&entry.group);
            Some(shown)
        });
        shown.collect()
    }

    /// None if the module hides the command.
    fn menu_entry(&self, entry: &Declared, tab: TabId) -> Option<MenuEntry> {
        let manifest = &self.shown;
        let mut commands = manifest.contributes.commands.iter();
        let command = commands.find(|command| command.id == entry.command)?;
        let look = self.commands.look(manifest, command, Some(tab))?;
        let choice = |argument| MenuChoice {
            module: manifest.id.clone(),
            command: command.id.clone(),
            argument,
        };
        let action = match self.menus.get(&command.id) {
            Some((items, _)) => {
                let language = self.commands.language();
                MenuAction::Open(submenu(items, manifest, language, &choice))
            }
            None => MenuAction::Invoke(choice(None)),
        };
        Some(MenuEntry {
            title: look.title.unwrap_or_default(),
            is_enabled: !look.disabled,
            is_checked: look.checked,
            has_line_above: false,
            action,
        })
    }
}

fn submenu(
    items: &[MenuItem],
    manifest: &Manifest,
    language: &str,
    choice: &dyn Fn(Option<String>) -> MenuChoice,
) -> Vec<MenuEntry> {
    let entries = items.iter().map(|item| MenuEntry {
        title: manifest.translate(language, &item.title),
        is_enabled: !item.disabled,
        is_checked: item.checked,
        has_line_above: item.separator,
        action: if item.children.is_empty() {
            MenuAction::Invoke(choice(Some(item.argument.clone())))
        } else {
            MenuAction::Open(submenu(&item.children, manifest, language, choice))
        },
    });
    entries.collect()
}

impl ClickTarget {
    fn is_at(&self, location: MenuLocation) -> bool {
        match location {
            MenuLocation::Link => self.link.is_some(),
            MenuLocation::Image => self.media_kind == Some(MediaKind::Image),
            MenuLocation::Media => self.media_kind == Some(MediaKind::Player),
            MenuLocation::Selection => self.selection.is_some(),
            MenuLocation::Editable => self.is_editable,
            MenuLocation::Page => *self == Self::default(),
            _ => false,
        }
    }
}

/// The other menus belong to the interface.
pub(super) const fn is_in_page(location: MenuLocation) -> bool {
    !matches!(location, MenuLocation::Tab | MenuLocation::Main)
}
