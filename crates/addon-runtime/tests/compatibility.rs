//! Every version of the interface that was ever released still works on the current code.
//!
//! See COMPATIBILITY.md of module-api. With `MEOW_RECORD_RELEASE=<version>` the expected results of that
//! version are written instead of compared, which `cargo xtask api-record` does.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests may fail like tests"
)]

mod support {
    pub(crate) mod events;
    pub(crate) mod names;
}

use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use meow_addon_runtime::{Limits, Runtime};
use meow_module_api::{
    ApiVersion, Event, Grants, Manifest, StartReason, StopReason, feature,
    host::{HostInfo, ModuleRunner, Platform},
    network::{HeaderChange, ResourceKind, Rule, RuleAction, RuleCondition},
    pages::{PageScript, RunAt, ScriptWorld},
    testing::TestHost,
    ui::CommandInvocation,
};
use wit_parser::{Resolve, SourceMap, WorldId};

const API: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../module-api");

/// Folders of all released versions, at least one.
fn releases() -> Vec<PathBuf> {
    let folders = fs::read_dir(format!("{API}/compat"))
        .unwrap()
        .map(|entry| entry.unwrap().path());
    let releases: Vec<_> = folders
        .filter(|folder| folder.join("add-on.wasm").exists())
        .collect();
    assert!(!releases.is_empty(), "no released version found");
    releases
}

/// Compares with what was recorded, or records it.
fn expect(release: &Path, file: &str, actual: &str, fits: impl Fn(&str) -> bool) {
    let path = release.join(file);
    let recording = env::var_os("MEOW_RECORD_RELEASE");
    if recording.is_some() && recording.as_deref() == release.file_name() {
        fs::write(path, actual).unwrap();
        return;
    }
    let recorded = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
    if !fits(&recorded) {
        let found = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(file);
        fs::write(&found, actual).unwrap();
        panic!(
            "{} does not fit any more, compare it with {}",
            path.display(),
            found.display()
        );
    }
}

#[test]
fn add_ons_of_every_release_behave_as_they_did_then() {
    let runtime = Runtime::new().unwrap();
    for release in releases() {
        let wasm = fs::read(release.join("add-on.wasm")).unwrap();
        let manifest = fs::read_to_string(release.join("meow-module.json")).unwrap();
        let manifest = Manifest::from_json(&manifest, ApiVersion::CURRENT).unwrap();
        let add_on = runtime.load(&wasm, Limits::default()).unwrap();

        let actual = run(manifest, || add_on.create());

        expect(&release, "behaviour.txt", &actual, |recorded| {
            recorded == actual
        });
    }
}

/// Everything an add-on notices and causes when it gets every event and uses every function.
fn run(manifest: Manifest, create: impl FnOnce() -> Box<dyn meow_module_api::Module>) -> String {
    // Fixed, so that additions to the current version do not show up.
    let info = HostInfo::new(ApiVersion::CURRENT, "1.2.3", Platform::Linux)
        .locale("de-DE")
        .features([feature::NETWORK_RULES.to_owned()]);
    let host = Arc::new(TestHost::with_info(info));
    host.set_setting("toggle", true);
    let grants = Grants::new(manifest.permissions.iter().copied());
    let reason = StartReason::Updated {
        from: "0.9.0".to_owned(),
    };

    let mut runner =
        ModuleRunner::start(manifest, create, Arc::clone(&host) as _, grants, &reason).unwrap();
    for event in support::events::all() {
        runner.deliver(&event).unwrap();
    }
    runner
        .deliver(&Event::CommandInvoked(CommandInvocation::new("run")))
        .unwrap();
    runner.stop(StopReason::Shutdown).unwrap();

    let logs = host
        .logs()
        .into_iter()
        .map(|(level, message)| format!("{level}: {message}\n"));
    let calls = host.calls().into_iter().map(|call| format!("{call}\n"));
    logs.chain(calls).collect()
}

#[test]
fn rules_and_page_scripts_arrive_completely() {
    let host = Arc::new(TestHost::new());
    host.set_setting("toggle", true);
    let release = PathBuf::from(API).join("compat/1.0");
    let wasm = fs::read(release.join("add-on.wasm")).unwrap();
    let add_on = Runtime::new()
        .unwrap()
        .load(&wasm, Limits::default())
        .unwrap();
    let manifest = fs::read_to_string(release.join("meow-module.json")).unwrap();
    let manifest = Manifest::from_json(&manifest, ApiVersion::CURRENT).unwrap();
    let grants = Grants::new(manifest.permissions.iter().copied());
    let (create, reason) = (|| add_on.create(), StartReason::Normal);
    let mut runner =
        ModuleRunner::start(manifest, create, Arc::clone(&host) as _, grants, &reason).unwrap();

    runner
        .deliver(&Event::CommandInvoked(CommandInvocation::new("run")))
        .unwrap();

    assert_eq!(host.rules("ads"), expected_rules());
    let script = PageScript::new("hide", ["*://*.example/*".parse().unwrap()])
        .excludes(["https://b.example/*".parse().unwrap()])
        .script("1")
        .style("p{}")
        .run_at(RunAt::DocumentStart)
        .world(ScriptWorld::Page)
        .all_frames(true);
    assert_eq!(host.script("hide"), Some(script));
}

fn expected_rules() -> Vec<Rule> {
    let condition = RuleCondition::new()
        .url("||ads.example^")
        .kinds([ResourceKind::Script])
        .excluded_kinds([ResourceKind::Image])
        .initiators(["a.example".to_owned()])
        .excluded_initiators(["b.example".to_owned()])
        .methods(["GET".to_owned()])
        .third_party(true)
        .case_sensitive(true);
    let (name, value) = ("x-test".to_owned(), "1".to_owned());
    let changes = vec![
        HeaderChange::Set {
            name: name.clone(),
            value: value.clone(),
        },
        HeaderChange::Append { name, value },
        HeaderChange::Remove {
            name: "cookie".to_owned(),
        },
    ];
    let actions = [
        RuleAction::Block,
        RuleAction::Allow,
        RuleAction::UpgradeScheme,
        RuleAction::Redirect("https://c.example/".to_owned()),
        RuleAction::RequestHeaders(changes.clone()),
        RuleAction::ResponseHeaders(changes),
    ];
    actions
        .map(|action| Rule::new(condition.clone(), action).priority(7_u32))
        .into()
}

#[test]
fn no_released_name_disappears() {
    let current = support::names::all();
    for release in releases() {
        let actual = current.join("\n");

        expect(&release, "names.txt", &actual, |recorded| {
            recorded
                .lines()
                .all(|name| current.iter().any(|known| known == name))
        });
    }
}

#[test]
fn the_interface_description_only_grows() {
    let current = PathBuf::from(API);
    for release in releases() {
        let (resolve, released, now) = parse_both(&release, &current);
        let name = release.display();
        wit_component::semver_check(resolve, released, now).unwrap_or_else(|error| {
            panic!("the interface breaks add-ons built for {name}: {error:#}")
        });

        if release.ends_with(ApiVersion::CURRENT.to_string()) {
            let (resolve, released, now) = parse_both(&release, &current);
            wit_component::semver_check(resolve, now, released)
                .unwrap_or_else(|_| panic!("{name} is released, additions need a new version"));
        }
    }
}

/// Reads two versions of the interface side by side.
fn parse_both(released: &Path, current: &Path) -> (Resolve, WorldId, WorldId) {
    let mut resolve = Resolve::default();
    let mut add = |folder: &Path, version: &str| {
        let mut sources = SourceMap::new();
        for entry in fs::read_dir(folder.join("wit")).unwrap() {
            let path = entry.unwrap().path();
            // Both may have the same version, which cannot be loaded twice.
            let text = fs::read_to_string(&path).unwrap();
            let own = format!("meow:module@{}.0;", ApiVersion::CURRENT);
            sources.push(
                &path,
                text.replace(&own, &format!("meow:module@{version};")),
            );
        }
        let package = resolve.push_group(sources.parse().unwrap()).unwrap();
        resolve.select_world(&[package], Some("add-on")).unwrap()
    };
    let released = add(released, "0.0.1");
    let current = add(current, "0.0.2");
    (resolve, released, current)
}

#[test]
fn all_places_name_the_same_version() {
    let version = ApiVersion::CURRENT;
    let manifest = fs::read_to_string(format!("{API}/Cargo.toml")).unwrap();
    let wit = fs::read_to_string(format!("{API}/wit/world.wit")).unwrap();

    assert!(manifest.contains(&format!("version = \"{version}.0\"")));
    assert!(wit.contains(&format!("package meow:module@{version}.0;")));
}
