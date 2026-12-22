//! The buttons of modules in the toolbar.

use std::collections::{BTreeMap, HashMap};

use meow_module_api::{
    Manifest,
    contribute::{Command, ToolbarButton},
    ui::CommandState,
};
use meow_ui_protocol::{ModuleButton, ModuleButtonChoice, TabId};
use serde::{Deserialize, Serialize};

use super::{Modules, allowance::Kept};

/// Which buttons the user wants to see, by module and command. Only what differs from the manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct ButtonChoices(BTreeMap<String, BTreeMap<String, bool>>);

impl ButtonChoices {
    fn is_shown(&self, module: &str, button: &ToolbarButton) -> bool {
        let choice = self
            .0
            .get(module)
            .and_then(|buttons| buttons.get(&button.command));
        choice.copied().unwrap_or(!button.hidden)
    }

    pub(crate) fn set(&mut self, module: &str, button: &ToolbarButton, shown: bool) {
        let buttons = self.0.entry(module.to_owned()).or_default();
        if shown == button.hidden {
            buttons.insert(button.command.clone(), shown);
        } else {
            buttons.remove(&button.command);
        }
        if buttons.is_empty() {
            self.reset(module);
        }
    }

    pub(crate) fn reset(&mut self, module: &str) {
        self.0.remove(module);
    }

    pub(super) fn describe(&self, manifest: &Manifest) -> Vec<ModuleButtonChoice> {
        declared(manifest)
            .map(|(button, command)| ModuleButtonChoice {
                command: command.id.clone(),
                title: command.title.clone(),
                shown: self.is_shown(&manifest.id, button),
                default: !button.hidden,
            })
            .collect()
    }
}

/// How the commands of a module look at the moment.
#[derive(Default)]
pub(super) struct CommandStates {
    everywhere: HashMap<String, (CommandState, Kept)>,
    in_tabs: HashMap<TabId, HashMap<String, (CommandState, Kept)>>,
    language: String,
}

impl CommandStates {
    pub(super) fn set_language(&mut self, language: &str) {
        language.clone_into(&mut self.language);
    }

    fn set(&mut self, command: String, tab: Option<TabId>, state: Option<(CommandState, Kept)>) {
        let states = match tab {
            Some(tab) => self.in_tabs.entry(tab).or_default(),
            None => &mut self.everywhere,
        };
        match state {
            Some(state) => states.insert(command, state),
            None => states.remove(&command),
        };
    }

    fn get(&self, command: &str, tab: Option<TabId>) -> Option<&CommandState> {
        let in_tab = tab.and_then(|tab| self.in_tabs.get(&tab)?.get(command));
        let state = in_tab.or_else(|| self.everywhere.get(command));
        state.map(|(state, _)| state)
    }

    pub(super) fn language(&self) -> &str {
        &self.language
    }

    /// How a command looks, with title and icon in any case. None if the module hides it.
    pub(super) fn look(
        &self,
        manifest: &Manifest,
        command: &Command,
        tab: Option<TabId>,
    ) -> Option<CommandState> {
        let mut state = self.get(&command.id, tab).cloned().unwrap_or_default();
        state.title = Some(state.title.map_or_else(
            || command.title.clone(),
            |title| manifest.translate(&self.language, &title),
        ));
        state.icon = state.icon.or_else(|| command.icon.clone());
        (!state.hidden).then_some(state)
    }
}

fn button(manifest: &Manifest, command: &Command, look: CommandState) -> ModuleButton {
    ModuleButton {
        module: manifest.id.clone(),
        command: command.id.clone(),
        title: look.title.unwrap_or_default(),
        icon: look.icon,
        disabled: look.disabled,
        checked: look.checked,
        badge: look.badge,
    }
}

impl Modules {
    pub(crate) fn set_command_state(
        &mut self,
        module: usize,
        command: String,
        tab: Option<TabId>,
        state: Option<(CommandState, Kept)>,
    ) {
        if let Some(module) = self.running.get_mut(&module) {
            module.commands.set(command, tab, state);
        }
    }

    /// Removes the buttons of a module that does not run any more.
    pub(crate) fn remove_buttons(&mut self, module: usize) {
        if let Some(module) = self.running.get_mut(&module) {
            module.has_ended = true;
        }
    }

    /// Whether the user can trigger the command at the moment.
    pub(crate) fn is_enabled(&self, module: usize, command: &str, tab: Option<TabId>) -> bool {
        let state = self.running.get(&module);
        let state = state.and_then(|module| module.commands.get(command, tab));
        state.is_none_or(|state| !state.disabled && !state.hidden)
    }

    pub(crate) fn forget_tab(&mut self, tab: TabId) {
        for module in self.running.values_mut() {
            module.commands.in_tabs.remove(&tab);
        }
    }

    /// The buttons that a window shows while this tab is visible.
    pub(crate) fn buttons(&self, tab: Option<TabId>, choices: &ButtonChoices) -> Vec<ModuleButton> {
        let modules = self.running.values().filter(|module| !module.has_ended);
        let buttons = modules.flat_map(|module| {
            let manifest = &module.shown;
            declared(manifest)
                .filter(|(button, _)| choices.is_shown(&manifest.id, button))
                .filter_map(move |(_, command)| {
                    let look = module.commands.look(manifest, command, tab)?;
                    Some(button(manifest, command, look))
                })
        });
        buttons.collect()
    }

    /// The button of a module for this command.
    pub(crate) fn find_button(&self, module: usize, command: &str) -> Option<&ToolbarButton> {
        let mut buttons = self
            .running
            .get(&module)?
            .manifest
            .contributes
            .toolbar
            .iter();
        buttons.find(|button| button.command == command)
    }
}

/// The buttons of a manifest with their commands.
fn declared(manifest: &Manifest) -> impl Iterator<Item = (&ToolbarButton, &Command)> {
    let shown = &manifest.contributes;
    shown.toolbar.iter().filter_map(|button| {
        let mut commands = shown.commands.iter();
        let command = commands.find(|command| command.id == button.command)?;
        Some((button, command))
    })
}
