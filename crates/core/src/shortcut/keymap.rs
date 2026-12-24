//! Which combination does what in a profile.

use std::collections::BTreeMap;

use meow_ui_protocol::{
    BrowserAction, Platform, Shortcut, ShortcutGroup, ShortcutOwner, ShortcutProblem, ShortcutTopic,
};
use serde::{Deserialize, Serialize};

use super::{Key, KeyPress, KeyUse, table};

/// The combinations that the user chose, in the notation of [`KeyPress::parse`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct ChangedShortcuts {
    browser: BTreeMap<BrowserAction, String>,
    /// By the identifiers of the module and its command.
    modules: BTreeMap<String, BTreeMap<String, String>>,
}

impl ChangedShortcuts {
    fn get(&self, owner: &ShortcutOwner) -> Option<&String> {
        match owner {
            ShortcutOwner::Browser { action } => self.browser.get(action),
            ShortcutOwner::Module { module, command } => self.modules.get(module)?.get(command),
        }
    }

    fn set(&mut self, owner: ShortcutOwner, keys: String) {
        match owner {
            ShortcutOwner::Browser { action } => self.browser.insert(action, keys),
            ShortcutOwner::Module { module, command } => {
                let commands = self.modules.entry(module).or_default();
                commands.insert(command, keys)
            }
        };
    }

    pub(crate) fn reset(&mut self, owner: &ShortcutOwner) {
        match owner {
            ShortcutOwner::Browser { action } => {
                self.browser.remove(action);
            }
            ShortcutOwner::Module { module, command } => {
                if let Some(commands) = self.modules.get_mut(module) {
                    commands.remove(command);
                }
            }
        }
    }

    pub(crate) fn forget_module(&mut self, module: &str) {
        self.modules.remove(module);
    }
}

/// A command of a module with the combination that it asks for.
pub(crate) struct Declared {
    pub(crate) module: String,
    pub(crate) command: String,
    pub(crate) keys: String,
}

struct Entry {
    owner: ShortcutOwner,
    /// None for modules.
    topic: Option<ShortcutTopic>,
    usual: Vec<KeyPress>,
    keys: Vec<KeyPress>,
    is_changed: bool,
    problem: Option<ShortcutProblem>,
}

/// The shortcuts of the browser and of all modules. No combination belongs to two of them.
pub(crate) struct Keymap {
    platform: Platform,
    entries: Vec<Entry>,
    reserved: Vec<KeyPress>,
}

impl Keymap {
    /// What the user chose comes first, then the browser. The first module that wants a combination gets it.
    pub(crate) fn new(
        platform: Platform,
        changed: &ChangedShortcuts,
        declared: &[Declared],
    ) -> Self {
        let parse = |text: &str| KeyPress::parse(text, platform);
        let browser = table::GROUPS.iter().flat_map(|group| {
            group.shortcuts.iter().map(|usual| {
                let owner = ShortcutOwner::Browser {
                    action: usual.action,
                };
                let keys = usual.keys(platform).filter_map(parse).collect();
                (owner, Some(group.topic.clone()), keys)
            })
        });
        let modules = declared.iter().map(|declared| {
            let owner = ShortcutOwner::Module {
                module: declared.module.clone(),
                command: declared.command.clone(),
            };
            (owner, None, parse(&declared.keys).into_iter().collect())
        });
        let entries = browser.chain(modules).map(|(owner, topic, usual)| Entry {
            owner,
            topic,
            usual,
            keys: Vec::new(),
            is_changed: false,
            problem: None,
        });
        let mut keymap = Self {
            platform,
            entries: entries.filter(|entry| !entry.usual.is_empty()).collect(),
            reserved: table::reserved(platform).filter_map(parse).collect(),
        };
        keymap.apply(changed);
        keymap
    }

    fn apply(&mut self, changed: &ChangedShortcuts) {
        for index in 0..self.entries.len() {
            let entry = self.entries.get(index);
            let keys = entry.and_then(|entry| changed.get(&entry.owner));
            if let Some(key) = keys.and_then(|keys| KeyPress::parse(keys, self.platform)) {
                self.give(index, vec![key], true);
            }
        }
        for index in 0..self.entries.len() {
            let Some(entry) = self.entries.get(index) else {
                continue;
            };
            if entry.is_changed {
                let taken = entry
                    .usual
                    .first()
                    .and_then(|usual| self.taken(*usual, &entry.owner));
                if let Some(entry) = self.entries.get_mut(index)
                    && !entry.keys.is_empty()
                {
                    entry.problem = taken;
                }
            } else {
                self.give(index, entry.usual.clone(), false);
            }
        }
    }

    /// Gives an entry those of the combinations that are free.
    fn give(&mut self, index: usize, mut keys: Vec<KeyPress>, is_changed: bool) {
        let Some(entry) = self.entries.get(index) else {
            return;
        };
        let mut problem = None;
        keys.retain(|key| {
            let new = self.hindrance(*key, &entry.owner);
            let is_free = new.is_none();
            problem = problem.take().or(new);
            is_free
        });
        if let Some(entry) = self.entries.get_mut(index) {
            entry.problem = problem.filter(|_| keys.is_empty());
            entry.keys = keys;
            entry.is_changed = is_changed;
        }
    }

    fn entry(&self, owner: &ShortcutOwner) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.owner == *owner)
    }

    fn find(&self, key: KeyPress) -> Option<&Entry> {
        let key = key.normal();
        self.entries.iter().find(|entry| entry.keys.contains(&key))
    }

    /// What a combination is for.
    pub(crate) fn owner(&self, key: KeyPress) -> Option<&ShortcutOwner> {
        Some(&self.find(key)?.owner)
    }

    pub(crate) fn action(&self, key: KeyPress) -> Option<BrowserAction> {
        match self.owner(key)? {
            ShortcutOwner::Browser { action } => Some(*action),
            ShortcutOwner::Module { .. } => None,
        }
    }

    /// Modules may not need the combination at the moment.
    pub(crate) fn key_use(&self, key: KeyPress) -> KeyUse {
        match self.owner(key) {
            Some(ShortcutOwner::Browser { action }) if table::is_for_pages_first(*action) => {
                KeyUse::MeowAfterPage
            }
            Some(_) => KeyUse::Meow,
            None if self.is_given_up(key.normal()) => KeyUse::Page,
            None => KeyUse::Free,
        }
    }

    fn is_given_up(&self, key: KeyPress) -> bool {
        let mut entries = self.entries.iter();
        entries.any(|entry| entry.topic.is_some() && entry.usual.contains(&key))
    }

    /// The combination that menus show.
    pub(crate) fn key_of(&self, action: BrowserAction) -> Option<KeyPress> {
        let entry = self.entry(&ShortcutOwner::Browser { action })?;
        entry.keys.first().copied()
    }

    fn taken(&self, key: KeyPress, owner: &ShortcutOwner) -> Option<ShortcutProblem> {
        let by = self.owner(key).filter(|other| *other != owner)?;
        Some(ShortcutProblem::Taken { by: by.clone() })
    }

    /// Why nothing at all could have this combination, or `owner` not now.
    fn hindrance(&self, key: KeyPress, owner: &ShortcutOwner) -> Option<ShortcutProblem> {
        let is_own = self
            .entry(owner)
            .is_some_and(|entry| entry.topic.is_some() && entry.usual.contains(&key));
        if !is_own && !key.has_modifier() && !key.key.is_function() {
            return Some(ShortcutProblem::NeedsModifier);
        }
        let is_mac = self.platform == Platform::MacOs;
        // AltGr is the same as Ctrl and Alt for Windows, and Option types characters on macOS.
        let types_with_alt = key.alt && key.key.types() && key.command != is_mac && !key.control;
        if !is_own && (key.alt_graph || types_with_alt || self.reserved.contains(&key)) {
            return Some(ShortcutProblem::Reserved);
        }
        self.taken(key, owner)
    }

    /// Why the user cannot choose this combination.
    pub(crate) fn problem(&self, key: KeyPress, owner: &ShortcutOwner) -> Option<ShortcutProblem> {
        // Every keyboard types something else with it.
        let is_elsewhere = key.key == Key::Named("Slash");
        let other = is_elsewhere.then_some(ShortcutProblem::Reserved);
        self.hindrance(key.normal(), owner).or(other)
    }

    /// Changes a combination in the settings. Returns false if it does not fit.
    pub(crate) fn assign(
        &self,
        changed: &mut ChangedShortcuts,
        owner: ShortcutOwner,
        keys: &str,
    ) -> bool {
        let Some(key) = KeyPress::parse(keys, self.platform) else {
            return false;
        };
        let Some(entry) = self.entry(&owner) else {
            return false;
        };
        if self.problem(key, &owner).is_some() {
            return false;
        }
        if entry.usual.first() == Some(&key) {
            changed.reset(&owner);
        } else {
            changed.set(owner, key.to_string());
        }
        true
    }

    /// Lists everything. `names` returns what a module and its command are called.
    pub(crate) fn describe(
        &self,
        names: impl Fn(&str, &str) -> Option<(String, String)>,
    ) -> Vec<ShortcutGroup> {
        let mut groups: Vec<ShortcutGroup> = Vec::new();
        for entry in &self.entries {
            let (topic, title) = match (&entry.owner, &entry.topic) {
                (ShortcutOwner::Module { module, command }, _) => {
                    let Some((name, title)) = names(module, command) else {
                        continue;
                    };
                    (ShortcutTopic::Module { name }, Some(title))
                }
                (ShortcutOwner::Browser { .. }, Some(topic)) => (topic.clone(), None),
                (ShortcutOwner::Browser { .. }, None) => continue,
            };
            let shortcut = Shortcut {
                owner: entry.owner.clone(),
                title,
                keys: entry.keys.iter().map(KeyPress::to_string).collect(),
                changed: entry.is_changed,
                problem: entry.problem.clone(),
            };
            match groups.last_mut().filter(|group| group.topic == topic) {
                Some(group) => group.shortcuts.push(shortcut),
                None => groups.push(ShortcutGroup {
                    topic,
                    shortcuts: vec![shortcut],
                }),
            }
        }
        groups
    }
}

#[cfg(test)]
mod tests;
