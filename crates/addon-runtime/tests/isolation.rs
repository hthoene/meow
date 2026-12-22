//! A misbehaving add-on is ended and leaves the browser alone.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests may fail like tests"
)]

use std::{fs, sync::Arc, time::Duration};

use meow_addon_runtime::{Limits, LoadError, Runtime};
use meow_module_api::{
    ApiVersion, Error, Event, Grants, Manifest, StartReason,
    host::{Failure, ModuleRunner},
    testing::TestHost,
    ui::CommandInvocation,
};

const RELEASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../module-api/compat/1.0");

fn start(limits: Limits, grants: Grants) -> ModuleRunner {
    let wasm = fs::read(format!("{RELEASE}/add-on.wasm")).unwrap();
    let manifest = fs::read_to_string(format!("{RELEASE}/meow-module.json")).unwrap();
    let manifest = Manifest::from_json(&manifest, ApiVersion::CURRENT).unwrap();
    let add_on = Runtime::new().unwrap().load(&wasm, limits).unwrap();
    let host = Arc::new(TestHost::new());
    let reason = StartReason::Installed;
    ModuleRunner::start(manifest, || add_on.create(), host, grants, &reason).unwrap()
}

fn send(runner: &mut ModuleRunner, command: &str) -> Result<(), Failure> {
    runner.deliver(&Event::CommandInvoked(CommandInvocation::new(command)))
}

fn crash_message(outcome: Result<(), Failure>) -> String {
    match outcome {
        Err(Failure::Crashed(error)) => error.message().to_owned(),
        other => panic!("expected a crash, got {other:?}"),
    }
}

#[test]
fn a_crashed_add_on_does_not_run_again() {
    let mut runner = start(Limits::default(), Grants::default());

    assert!(crash_message(send(&mut runner, "crash")).contains("unreachable"));
    assert_eq!(send(&mut runner, "other"), Err(Failure::Ended));
}

#[test]
fn an_endless_loop_is_interrupted() {
    let limits = Limits {
        call: Duration::from_millis(100),
        ..Limits::default()
    };
    let mut runner = start(limits, Grants::default());

    assert!(crash_message(send(&mut runner, "hang")).contains("interrupt"));
}

#[test]
fn an_add_on_cannot_use_more_memory_than_allowed() {
    let limits = Limits {
        memory: 8 << 20,
        ..Limits::default()
    };
    let mut runner = start(limits, Grants::default());

    assert!(crash_message(send(&mut runner, "fill-memory")).contains("memory"));
}

#[test]
fn an_error_of_an_add_on_keeps_its_kind_and_the_add_on_running() {
    let mut runner = start(Limits::default(), Grants::default());

    let error = Error::new(meow_module_api::ErrorKind::Io, "on purpose");
    assert_eq!(send(&mut runner, "fail"), Err(Failure::Error(error)));
    assert_eq!(send(&mut runner, "other"), Ok(()));
}

#[test]
fn an_add_on_without_permission_is_refused_by_the_browser() {
    let mut runner = start(Limits::default(), Grants::default());

    let Err(Failure::Error(error)) = send(&mut runner, "run") else {
        panic!("the call should fail");
    };
    assert_eq!(error.message(), "permission `tabs` is not granted");
}

#[test]
fn other_files_are_not_loaded() {
    let loaded = Runtime::new().unwrap().load(b"not wasm", Limits::default());

    assert!(matches!(loaded, Err(LoadError::Invalid(_))));
}
