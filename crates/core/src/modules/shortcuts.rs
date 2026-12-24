//! What modules want keyboard shortcuts for.

use super::Modules;
use crate::shortcut::Declared;

impl Modules {
    /// In the order in which the modules get what they ask for.
    pub(crate) fn declared_shortcuts(&self) -> Vec<Declared> {
        let modules = self.running.values();
        let declared = modules.flat_map(|module| {
            let commands = module.manifest.contributes.commands.iter();
            commands.filter_map(|command| {
                Some(Declared {
                    module: module.manifest.id.clone(),
                    command: command.id.clone(),
                    keys: command.shortcut.as_ref()?.to_string(),
                })
            })
        });
        declared.collect()
    }

    /// What a module and its command are called.
    pub(crate) fn command_names(&self, module: &str, command: &str) -> Option<(String, String)> {
        let module = &self.running.get(&self.find(module)?)?.shown;
        let mut commands = module.contributes.commands.iter();
        let command = commands.find(|known| known.id == command)?;
        Some((module.name.clone(), command.title.clone()))
    }

    /// The number of a module, unless it broke down.
    pub(crate) fn find_running(&self, id: &str) -> Option<usize> {
        let index = self.find(id)?;
        let module = self.running.get(&index)?;
        (!module.has_ended).then_some(index)
    }
}
