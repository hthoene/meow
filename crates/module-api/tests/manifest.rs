//! What manifests are accepted, now and by every later version.
#![expect(clippy::expect_used, reason = "helpers of tests may fail like tests")]

use meow_module_api::{
    ApiVersion, EventKind, Incompatible, Manifest, Permission, Shortcut, StartMode, Translation,
    contribute::{Command, Contributions, MenuEntry, MenuLocation, Setting},
    host::{HostInfo, Platform},
    settings::{SettingKind, SettingValue, TimeSpan, TimeUnit},
};

const CURRENT: ApiVersion = ApiVersion::CURRENT;

fn manifest() -> Manifest {
    Manifest::new("notes", "Notes", "1.0.0", CURRENT)
}

fn problem(manifest: &Manifest) -> String {
    manifest
        .validate()
        .expect_err("the manifest should be rejected")
        .to_string()
}

#[test]
fn a_manifest_survives_being_written_and_read() {
    let toggle = Setting::new("sync", "Sync notes", SettingKind::Toggle { default: true });
    let manifest = manifest()
        .permissions([Permission::Tabs, Permission::Pages])
        .sites(["*://*.example.com/*".parse().unwrap()])
        .events([EventKind::TabClosed])
        .start(StartMode::AfterStartup)
        .contributes(
            Contributions::new()
                .commands([Command::new("open", "Open").shortcut("Mod+Shift+N".parse().ok())])
                .menus([MenuEntry::new(MenuLocation::Selection, "open")])
                .settings([toggle.description("Between your devices")]),
        );
    let json = serde_json::to_string(&manifest).unwrap();

    assert_eq!(Manifest::from_json(&json, CURRENT), Ok(manifest));
}

#[test]
fn unknown_keys_are_ignored() {
    let json = r#"{
        "id": "notes", "name": "Notes", "version": "1", "api": "1.0",
        "invented-later": { "deep": [1, 2] },
        "contributes": { "commands": [{ "id": "a", "title": "A", "colour": "red" }], "widgets": [] }
    }"#;

    let manifest = Manifest::from_json(json, CURRENT).unwrap();

    assert_eq!(manifest.contributes.commands, [Command::new("a", "A")]);
}

#[test]
fn a_manifest_for_a_newer_interface_says_so_even_if_it_uses_unknown_names() {
    let json = r#"{
        "id": "notes", "name": "Notes", "version": "1", "api": "1.9",
        "permissions": ["telepathy"]
    }"#;
    let offered = ApiVersion::new(1, 3);
    let needed = ApiVersion::new(1, 9);

    let read = Manifest::from_json(json, offered);

    assert_eq!(read, Err(Incompatible::NeedsApi { needed, offered }));
}

#[test]
fn a_module_runs_on_its_own_and_every_later_minor_version() {
    let built_for = ApiVersion::new(1, 2);

    assert!(ApiVersion::new(1, 2).supports(built_for));
    assert!(ApiVersion::new(1, 40).supports(built_for));
    assert!(!ApiVersion::new(1, 1).supports(built_for));
    assert!(!ApiVersion::new(2, 5).supports(built_for));
}

#[test]
fn a_missing_feature_is_named() {
    let info = HostInfo::new(CURRENT, "1.0.0", Platform::Windows).features(["a".to_owned()]);
    let needs = |feature: &str| manifest().requires([feature.to_owned()]);

    assert_eq!(info.check(&needs("a")), Ok(()));
    assert_eq!(
        info.check(&needs("b")),
        Err(Incompatible::NeedsFeature("b".to_owned()))
    );
}

#[test]
fn an_event_without_its_permission_is_rejected() {
    let tab_events = manifest().events([EventKind::TabCreated]);

    assert!(problem(&tab_events).contains("`tab-created` needs the permission `tabs`"));
    assert_eq!(
        tab_events
            .optional_permissions([Permission::Tabs])
            .validate(),
        Ok(())
    );
}

#[test]
fn contradictions_between_contributions_are_rejected() {
    let with = |contributes| problem(&manifest().contributes(contributes));
    let twice = [
        Command::new("open", "Open"),
        Command::new("open", "Open again"),
    ];
    let undeclared = [MenuEntry::new(MenuLocation::Tab, "close")];
    let kind = SettingKind::Integer {
        default: 90,
        min: 0,
        max: 10,
    };
    let default = [Setting::new("depth", "Depth", kind)];
    let toggle = SettingKind::Toggle { default: true };
    let needy = [Setting::new("sync", "Sync", toggle).needs("online".to_owned())];

    assert!(with(Contributions::new().commands(twice)).contains("`open` is declared twice"));
    assert!(with(Contributions::new().menus(undeclared)).contains("`close` is used but not"));
    assert!(with(Contributions::new().settings(default)).contains("default of setting `depth`"));
    assert!(with(Contributions::new().settings(needy)).contains("`online` is needed but not"));
}

#[test]
fn settings_accept_only_fitting_values() {
    let number = SettingKind::Integer {
        default: 1,
        min: 0,
        max: 10,
    };
    let color = SettingKind::Color {
        default: "#1e90ff".to_owned(),
    };

    assert!(number.accepts(&SettingValue::Integer(10)));
    assert!(!number.accepts(&SettingValue::Integer(11)));
    assert!(!number.accepts(&SettingValue::Bool(true)));
    assert!(color.accepts(&"#ABCDEF".into()));
    assert!(!color.accepts(&"red".into()));

    let time = SettingKind::TimeSpan {
        default: TimeSpan::new(1, TimeUnit::Days),
        min: TimeSpan::new(10, TimeUnit::Minutes),
        max: TimeSpan::new(60, TimeUnit::Days),
    };
    for (text, fits) in [
        ("10m", true),
        ("9m", false),
        ("1h", true),
        ("0h", false),
        ("61d", false),
    ] {
        assert_eq!(time.accepts(&text.into()), fits, "{text}");
    }
}

#[test]
fn shortcuts_are_written_in_one_way() {
    let written = |text: &str| {
        text.parse::<Shortcut>()
            .map(|shortcut| shortcut.to_string())
    };

    assert_eq!(written("Shift+Mod+B").as_deref(), Ok("Mod+Shift+B"));
    assert_eq!(written("F5").as_deref(), Ok("F5"));
    for wrong in [
        "B", "Shift+B", "Mod+", "Mod+b", "Mod+F25", "Hyper+B", "+B", "",
    ] {
        assert!(written(wrong).is_err(), "{wrong}");
    }
}

fn translated() -> Manifest {
    let language =
        |tag: &str, open: &str| Translation::new(tag).texts([("Open".to_owned(), open.to_owned())]);
    manifest()
        .contributes(Contributions::new().commands([Command::new("open", "Open")]))
        .translations([language("pt", "Abrir"), language("pt-BR", "Abra")])
}

#[test]
fn texts_use_the_closest_language_and_stay_english_without_one() {
    let title = |locale: &str| {
        translated().localized(locale).contributes.commands[0]
            .title
            .clone()
    };

    assert_eq!(title("pt-BR"), "Abra");
    assert_eq!(title("pt-PT"), "Abrir");
    assert_eq!(title("fr"), "Open");
    assert_eq!(translated().localized("pt").name, "Notes");
}

#[test]
fn missing_translations_are_listed() {
    assert_eq!(translated().untranslated("pt"), ["Notes"]);
    assert_eq!(translated().untranslated("fr"), ["Notes", "Open"]);
}
