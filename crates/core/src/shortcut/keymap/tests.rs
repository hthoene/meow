use meow_ui_protocol::{BrowserAction, Platform, ShortcutOwner, ShortcutProblem};

use super::{ChangedShortcuts, Declared, KeyPress, KeyUse, Keymap};

fn press(text: &str) -> KeyPress {
    KeyPress::parse(text, Platform::Linux).unwrap()
}

fn browser(action: BrowserAction) -> ShortcutOwner {
    ShortcutOwner::Browser { action }
}

fn command(keys: &str) -> Declared {
    Declared {
        module: "probe".to_owned(),
        command: keys.to_lowercase(),
        keys: keys.to_owned(),
    }
}

fn of_module(declared: &Declared) -> ShortcutOwner {
    ShortcutOwner::Module {
        module: declared.module.clone(),
        command: declared.command.clone(),
    }
}

/// The browser with this change of its shortcuts.
fn changed(action: BrowserAction, keys: &str) -> (Keymap, ChangedShortcuts) {
    let mut changed = ChangedShortcuts::default();
    let keymap = Keymap::new(Platform::Linux, &changed, &[]);
    assert!(keymap.assign(&mut changed, browser(action), keys));
    (Keymap::new(Platform::Linux, &changed, &[]), changed)
}

#[test]
fn every_usual_shortcut_works_on_every_system() {
    for platform in [Platform::Windows, Platform::Linux, Platform::MacOs] {
        let keymap = Keymap::new(platform, &ChangedShortcuts::default(), &[]);
        for entry in &keymap.entries {
            assert_eq!(entry.keys, entry.usual, "{:?}", entry.owner);
        }
    }
}

#[test]
fn a_changed_shortcut_replaces_all_usual_ones() {
    let (keymap, _) = changed(BrowserAction::Reload, "Alt+Shift+R");
    let action = Some(BrowserAction::Reload);
    assert_eq!(keymap.action(press("Alt+Shift+R")), action);
    assert_eq!(
        keymap.key_of(BrowserAction::Reload),
        Some(press("Alt+Shift+R"))
    );
    for usual in ["Mod+R", "F5"] {
        assert_eq!(keymap.action(press(usual)), None);
        // Chromium must not use it either.
        assert_eq!(keymap.key_use(press(usual)), KeyUse::Page);
    }
}

#[test]
fn a_free_combination_can_go_to_something_else() {
    let (keymap, mut settings) = changed(BrowserAction::Reload, "Alt+Shift+R");
    assert!(keymap.assign(&mut settings, browser(BrowserAction::Print), "F5"));
    let keymap = Keymap::new(Platform::Linux, &settings, &[]);
    assert_eq!(keymap.action(press("F5")), Some(BrowserAction::Print));
    assert_eq!(keymap.key_use(press("F5")), KeyUse::MeowAfterPage);
    // The rest returns.
    settings.reset(&browser(BrowserAction::Reload));
    let keymap = Keymap::new(Platform::Linux, &settings, &[]);
    assert_eq!(keymap.action(press("Mod+R")), Some(BrowserAction::Reload));
    assert_eq!(keymap.action(press("F5")), Some(BrowserAction::Print));
}

#[test]
fn choosing_the_usual_combination_changes_nothing() {
    let (_, settings) = changed(BrowserAction::NewTab, "Mod+T");
    assert_eq!(settings, ChangedShortcuts::default());
}

#[test]
fn combinations_that_someone_needs_are_refused() {
    let keymap = Keymap::new(Platform::Linux, &ChangedShortcuts::default(), &[]);
    let owner = browser(BrowserAction::NewTab);
    let problem = |keys| keymap.problem(press(keys), &owner);
    assert_eq!(problem("Mod+T"), None);
    assert_eq!(problem("Alt+T"), None);
    assert_eq!(problem("F9"), None);
    assert_eq!(problem("T"), Some(ShortcutProblem::NeedsModifier));
    assert_eq!(
        problem("Shift+Delete"),
        Some(ShortcutProblem::NeedsModifier)
    );
    let by = browser(BrowserAction::Print);
    assert_eq!(problem("Mod+P"), Some(ShortcutProblem::Taken { by }));
    // The last two type characters on many keyboards.
    for keys in ["Mod+C", "Alt+F4", "Mod+Alt+Q", "Mod+Slash"] {
        assert_eq!(problem(keys), Some(ShortcutProblem::Reserved), "{keys}");
    }
    let mut settings = ChangedShortcuts::default();
    assert!(!keymap.assign(&mut settings, owner, "Mod+P"));
}

#[test]
fn typing_is_no_shortcut() {
    let keymap = Keymap::new(Platform::Linux, &ChangedShortcuts::default(), &[]);
    assert_eq!(keymap.key_use(press("T")), KeyUse::Free);
    // AltGr arrives as Ctrl and Alt on Windows, and as Alt on Linux.
    assert_eq!(keymap.key_use(press("Mod+Alt+T")), KeyUse::Free);
    let typed = KeyPress {
        alt_graph: true,
        ..press("Alt+D")
    };
    assert_eq!(keymap.key_use(typed), KeyUse::Free);
    // Some keyboards need Shift for it.
    let zoom = KeyPress {
        shift: true,
        ..press("Mod+Plus")
    };
    assert_eq!(keymap.action(zoom), Some(BrowserAction::ZoomIn));
}

#[test]
fn a_module_gets_only_keys_that_nobody_uses() {
    let commands = ["Mod+T", "Ctrl+C", "Ctrl+Shift+E", "Mod+Shift+E", "Alt+F9"].map(command);
    let keys = |platform| {
        let keymap = Keymap::new(platform, &ChangedShortcuts::default(), &commands);
        let entries = keymap.entries.iter().filter(|entry| entry.topic.is_none());
        let working = entries.filter(|entry| !entry.keys.is_empty());
        working.map(|entry| entry.owner.clone()).collect::<Vec<_>>()
    };
    let [_, copy, control, module, function] = commands.each_ref().map(of_module);
    assert_eq!(keys(Platform::Linux), [control.clone(), function.clone()]);
    assert_eq!(keys(Platform::MacOs), [copy, control, module, function]);
}

#[test]
fn a_module_without_its_keys_can_get_others() {
    let declared = [command("Mod+T")];
    let owner = of_module(&declared[0]);
    let mut settings = ChangedShortcuts::default();
    let keymap = Keymap::new(Platform::Linux, &settings, &declared);
    let by = browser(BrowserAction::NewTab);
    let problem = Some(ShortcutProblem::Taken { by });
    assert_eq!(keymap.entry(&owner).unwrap().problem, problem);
    assert!(keymap.assign(&mut settings, owner.clone(), "Mod+Shift+Y"));
    let keymap = Keymap::new(Platform::Linux, &settings, &declared);
    assert_eq!(keymap.owner(press("Mod+Shift+Y")), Some(&owner));
    let shown = keymap.describe(|_, _| Some(("Probe".to_owned(), "Open".to_owned())));
    let shown = &shown.last().unwrap().shortcuts[0];
    assert_eq!(
        (&*shown.keys, shown.changed),
        (&["Mod+Shift+Y".to_owned()][..], true)
    );
}
