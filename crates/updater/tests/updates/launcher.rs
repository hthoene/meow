//! Runs the real launcher with a copy of this test program in the place of the browser.

use std::{
    env, fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    sync::{PoisonError, RwLock},
    thread,
    time::{Duration, Instant},
};

use meow_updater::{Installation, Version};
use tempfile::TempDir;

use crate::publisher;

const OLD: Version = Version::new(1, 0, 0);
const NEW: Version = Version::new(1, 1, 0);

/// What the copy does when it is started as a browser.
const BEHAVIOUR: &str = "behaviour";

/// Written to while programs are copied, read while one is started. A process that starts meanwhile
/// would briefly inherit the open copy, and Linux does not run a program that is open for writing.
static PROGRAMS: RwLock<()> = RwLock::new(());

/// Not a test of its own: this is what the copies of this program run.
#[test]
#[ignore = "started by the launcher in the other tests"]
fn browser_stand_in() {
    let executable = env::current_exe().unwrap();
    let Some(installation) = Installation::of_browser(&executable) else {
        return;
    };
    let _running = installation.mark_running().unwrap();
    let folder = executable.parent().unwrap();
    let version = folder.file_name().unwrap().to_str().unwrap();
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("../../started"))
        .unwrap();
    write!(log, "{version} ").unwrap();
    match fs::read_to_string(folder.join(BEHAVIOUR)).unwrap().as_str() {
        "works" => installation
            .confirm_start(&Version::parse(version).unwrap())
            .unwrap(),
        "closes early" => {}
        _ => panic!("crash on purpose"),
    }
}

fn install(behaviour_of_new: &str) -> (TempDir, Installation) {
    let folder = tempfile::tempdir().unwrap();
    let installation = publisher::install(folder.path(), &OLD, &[(BEHAVIOUR, b"works")]);
    publisher::place(
        &installation,
        &NEW,
        &[(BEHAVIOUR, behaviour_of_new.as_bytes())],
    );
    let _copying = PROGRAMS.write().unwrap_or_else(PoisonError::into_inner);
    for version in [OLD, NEW] {
        fs::copy(env::current_exe().unwrap(), installation.browser(&version)).unwrap();
    }
    fs::copy(env!("CARGO_BIN_EXE_meow-launcher"), installation.launcher()).unwrap();
    (folder, installation)
}

fn run_launcher(installation: &Installation, args: &[&str]) -> bool {
    let mut launcher = Command::new(installation.launcher());
    // Hides what the copies of this program report about themselves.
    launcher
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let starting = PROGRAMS.read().unwrap_or_else(PoisonError::into_inner);
    let mut launcher = launcher.spawn().unwrap();
    drop(starting);
    launcher.wait().unwrap().success()
}

fn start(installation: &Installation) {
    let stand_in = ["--ignored", "--exact", "launcher::browser_stand_in"];
    assert!(run_launcher(installation, &stand_in));
}

/// The launcher does not wait for a browser that it trusts, so the last start may take a moment.
fn assert_started(root: &Path, expected: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    let started = || fs::read_to_string(root.join("started")).unwrap_or_default();
    while started() != expected && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(started(), expected);
}

fn wait_until_closed(installation: &Installation) {
    while !run_launcher(installation, &["--meow-check-closed"]) {
        thread::yield_now();
    }
}

#[test]
fn a_new_version_takes_over_at_the_next_start_and_stays() {
    let (root, installation) = install("works");
    start(&installation);
    assert_started(root.path(), "1.0.0 ");
    wait_until_closed(&installation);
    assert!(run_launcher(&installation, &["--meow-activate", "1.1.0"]));
    start(&installation);
    assert_started(root.path(), "1.0.0 1.1.0 ");
    wait_until_closed(&installation);
    start(&installation);
    assert_started(root.path(), "1.0.0 1.1.0 1.1.0 ");
}

#[test]
fn a_new_version_that_crashes_is_replaced_by_the_previous_one() {
    let (root, installation) = install("crashes");
    installation.activate(&NEW).unwrap();
    start(&installation);
    assert_started(root.path(), "1.1.0 1.1.0 1.0.0 ");
    wait_until_closed(&installation);
    start(&installation);
    assert_started(root.path(), "1.1.0 1.1.0 1.0.0 1.0.0 ");
}

#[test]
fn a_new_version_without_a_program_is_replaced_by_the_previous_one() {
    let (root, installation) = install("works");
    installation.activate(&NEW).unwrap();
    fs::remove_file(installation.browser(&NEW)).unwrap();
    start(&installation);
    assert_started(root.path(), "1.0.0 ");
}

#[test]
fn a_new_version_that_is_closed_early_gets_another_chance() {
    let (root, installation) = install("closes early");
    installation.activate(&NEW).unwrap();
    start(&installation);
    start(&installation);
    assert_started(root.path(), "1.1.0 1.1.0 ");
}

#[test]
fn nothing_is_switched_while_a_browser_is_running() {
    let (root, installation) = install("works");
    installation.activate(&NEW).unwrap();
    let running = installation.mark_running().unwrap();
    assert!(!run_launcher(&installation, &["--meow-check-closed"]));
    start(&installation);
    assert_started(root.path(), "1.0.0 ");
    drop(running);
    wait_until_closed(&installation);
    start(&installation);
    assert_started(root.path(), "1.0.0 1.1.0 ");
}

#[test]
fn a_damaged_state_does_not_keep_meow_from_starting() {
    let (root, installation) = install("works");
    fs::write(root.path().join("state.json"), "{ \"curr").unwrap();
    start(&installation);
    assert_started(root.path(), "1.1.0 ");
}
