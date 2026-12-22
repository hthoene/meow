//! Keyboard shortcuts of modules.

use meow_module_api::{Manifest, Shortcut};
use meow_ui_protocol::Platform;
use tracing::warn;

use super::Modules;
use crate::{Key, KeyPress};

/// Everyone expects these keys to do what they do in every browser.
const TAKEN: &str = "
    Mod+A Mod+C Mod+D Mod+F Mod+G Mod+H Mod+J Mod+O Mod+P Mod+S Mod+U Mod+V Mod+X
    Mod+Y Mod+Z Mod+0 Mod+Plus Mod+Minus Mod+Shift+C Mod+Shift+G Mod+Shift+I
    Mod+Shift+J Mod+Shift+N Mod+Shift+P Mod+Shift+T Mod+Shift+V Mod+Shift+Z
    Mod+Shift+Delete Alt+F4 F1 F3 F7 F11 F12
";

/// The command of a module behind a combination.
pub(super) struct ModuleShortcut {
    press: KeyPress,
    module: usize,
    command: String,
}

/// The shortcuts of all modules with these numbers. The first one that wants a combination gets it.
pub(super) fn collect<'a>(
    manifests: impl Iterator<Item = (usize, &'a Manifest)>,
    platform: Platform,
) -> Vec<ModuleShortcut> {
    let taken = TAKEN.split_whitespace();
    let taken: Vec<_> = taken
        .filter_map(|shortcut| press_of(&shortcut.parse().ok()?, platform))
        .collect();
    let mut shortcuts: Vec<ModuleShortcut> = Vec::new();
    for (module, manifest) in manifests {
        for command in &manifest.contributes.commands {
            let Some(shortcut) = &command.shortcut else {
                continue;
            };
            let press = press_of(shortcut, platform);
            let press = press.filter(|press| {
                !press.is_shortcut()
                    && !taken.contains(press)
                    && !shortcuts.iter().any(|known| known.press == *press)
            });
            if let Some(press) = press {
                shortcuts.push(ModuleShortcut {
                    press,
                    module,
                    command: command.id.clone(),
                });
            } else {
                warn!(
                    module = manifest.id,
                    command = command.id,
                    "the shortcut is taken"
                );
            }
        }
    }
    shortcuts
}

fn press_of(shortcut: &Shortcut, platform: Platform) -> Option<KeyPress> {
    let has_control = shortcut.has_modifier("Ctrl");
    let is_mac = platform == Platform::MacOs;
    Some(KeyPress {
        key: Key::from_name(shortcut.key())?,
        command: shortcut.has_modifier("Mod") || (has_control && !is_mac),
        control: has_control && is_mac,
        shift: shortcut.has_modifier("Shift"),
        alt: shortcut.has_modifier("Alt"),
        alt_graph: false,
    })
}

impl Modules {
    /// The module and command behind a combination.
    pub(crate) fn shortcut(&self, key: KeyPress) -> Option<(usize, &str)> {
        let shortcut = self.shortcuts.iter().find(|known| known.press == key)?;
        let module = self.running.get(&shortcut.module)?;
        (!module.has_ended).then_some((shortcut.module, &shortcut.command))
    }
}

#[cfg(test)]
mod tests {
    use meow_module_api::{
        ApiVersion,
        contribute::{Command, Contributions},
    };

    use super::*;

    #[test]
    fn a_module_gets_only_keys_that_nobody_uses() {
        let shortcuts = ["Mod+T", "Ctrl+C", "Ctrl+Shift+B", "Mod+Shift+B", "Alt+F9"];
        let commands = shortcuts.map(|shortcut| {
            let parsed: Shortcut = shortcut.parse().unwrap();
            let id = shortcut.to_lowercase().replace('+', "-");
            Command::new(id, "Title").shortcut(parsed)
        });
        let manifest = Manifest::new("probe", "Probe", "1.0.0", ApiVersion::CURRENT)
            .contributes(Contributions::new().commands(commands));
        let commands = |platform| {
            let known = collect([(0, &manifest)].into_iter(), platform).into_iter();
            known.map(|known| known.command).collect::<Vec<_>>()
        };
        assert_eq!(commands(Platform::Linux), ["ctrl-shift-b", "alt-f9"]);
        let on_mac = ["ctrl-c", "ctrl-shift-b", "mod-shift-b", "alt-f9"];
        assert_eq!(commands(Platform::MacOs), on_mac);
    }
}
