//! Starts Meow the way an installed one starts after an update that does not work: the launcher has to
//! return to the version before. Then the same again after a restart from the interface, and at last a
//! restart that hands a password over through the launcher.

use std::{env::consts::EXE_SUFFIX, fs, path::Path};

use meow_updater::{Installation, InstalledFiles, Version};
use serde_json::{Value, json};

use super::{
    Start, close,
    page::evaluate,
    profiles::{expect, send},
    targets, wait,
};
use crate::{error::Error, files, package, runner};

/// Newer than every real version.
const DAMAGED: [Version; 2] = [Version::new(9999, 0, 0), Version::new(9999, 0, 1)];
const INTERFACE: &str = "meow://ui/index.html";
const CARD: &str = "meow://ui/update-card.html";
const EMPTY: &str = "about:blank";

/// Nothing is released at `address`, so only what is installed already can be new.
pub(super) fn check(
    root: &Path,
    bundle: &Path,
    start: &Start<'_>,
    address: &str,
) -> Result<(), Error> {
    let [first, second] = &DAMAGED;
    let installation = install(root, bundle)?;
    add_damaged(&installation, first)?;
    let program = installation.launcher();
    let data = start.data.join("installed");
    files::create_folder(&data)?;
    let settings = json!({ "updateAddress": address });
    files::write(&data.join("application.json"), settings.to_string())?;
    let start = Start {
        program: &program,
        data: &data,
        ..*start
    };
    let status = start.meow(&[])?.wait().map_err(|source| Error::Start {
        program: program.display().to_string(),
        source,
    })?;
    if !status.success() {
        return Err(Error::Smoke(format!("the launcher, but got {status}")));
    }
    expect_return(&installation, start.devtools, first)?;

    add_damaged(&installation, second)?;
    restart(start.devtools)?;
    expect_return(&installation, start.devtools, second)?;
    protect(&start)?;
    close(start.devtools, "url", EMPTY)?;
    wait("the end of the installed Meow", || {
        installation
            .is_running()
            .is_ok_and(|running| !running)
            .then_some(())
    })
}

/// Waits until the version before the damaged one is there.
fn expect_return(
    installation: &Installation,
    devtools: u16,
    damaged: &Version,
) -> Result<(), Error> {
    let state = installation.launcher().with_file_name("state.json");
    wait(&format!("a rejected version {damaged}"), || {
        let state: Value = serde_json::from_slice(&fs::read(&state).ok()?).ok()?;
        (state.get("rejected")? == &damaged.to_string()).then_some(())
    })?;
    wait("the version before the damaged one", || {
        let targets = targets(devtools);
        let is_open = |url: &str| targets.iter().any(|target| target["url"] == *url);
        (is_open(INTERFACE) && is_open(EMPTY)).then_some(())
    })
}

/// Chromium never lets go of the first profile, so Meow restarts to give it a password.
fn protect(start: &Start<'_>) -> Result<(), Error> {
    if cfg!(target_os = "macos") {
        // Meow refuses passwords there.
        return Ok(());
    }
    let command = json!({ "type": "protectProfile", "id": 1, "password": "smoke test" });
    send(start, &command)?;
    // A file is there instead of the folder with readable data.
    let place = start.data.join("profiles/profile-1");
    wait("a password after a restart by the launcher", || {
        place.is_file().then_some(())
    })?;
    expect(start, EMPTY)
}

/// Lets Meow find the new version, and restarts with the card about it.
fn restart(devtools: u16) -> Result<(), Error> {
    let run = |page: &str, script: &str| {
        let targets = targets(devtools);
        let page = targets.iter().find(|target| target["url"] == *page)?;
        evaluate(devtools, page, script)
    };
    let check = json!({ "type": "checkForUpdate" }).to_string();
    let check = format!("window.meow.send({}); true", Value::from(check));
    wait("the interface", || run(INTERFACE, &check))?;
    let open = "{ const button = document.getElementById('update'); \
                 if (!button.hidden) button.click(); \
                 !button.hidden }";
    wait("the button for the new version", || {
        (run(INTERFACE, open)? == true).then_some(())
    })?;
    let is_shown = "!document.getElementById('card').hidden";
    wait("the card for the new version", || {
        (run(CARD, is_shown)? == true).then_some(())
    })?;
    // The card closes with the click, often before it can answer. The rejected version proves the restart.
    run(CARD, "document.getElementById('step').click()");
    Ok(())
}

/// Moves `bundle` into an installation.
fn install(root: &Path, bundle: &Path) -> Result<Installation, Error> {
    let build = ["build", "--package", "meow-updater", "--locked"];
    runner::run(root, "cargo", &build)?;
    let folder = root.join("target/smoke");
    files::remove_folder(&folder)?;
    files::create_folder(&folder.join("versions"))?;
    let installation = Installation::at(&folder);
    let launcher = root.join(format!("target/debug/meow-launcher{EXE_SUFFIX}"));
    files::copy(&launcher, &installation.launcher())?;
    let version = package::version()?;
    files::rename(bundle, &installation.version_folder(&version))?;
    installation.complete(&version, &InstalledFiles::new())?;
    installation.activate(&version)?;
    Ok(installation)
}

/// Offers a version for the next start whose program ends right away.
fn add_damaged(installation: &Installation, damaged: &Version) -> Result<(), Error> {
    let folder = installation.version_folder(damaged);
    files::create_folder(&folder)?;
    if cfg!(windows) {
        let working = installation.browser(&package::version()?);
        files::copy(&working, &installation.browser(damaged))?;
        files::write(&folder.join("meow.dll"), "damaged")?;
    }
    installation.complete(damaged, &InstalledFiles::new())?;
    installation.activate(damaged)?;
    Ok(())
}
