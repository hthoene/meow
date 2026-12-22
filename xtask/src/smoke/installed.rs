//! Starts Meow the way an installed one starts after an update that does not work: the launcher has to
//! return to the version before.

use std::{env::consts::EXE_SUFFIX, ffi::OsStr, fs, path::Path, process::Command};

use meow_updater::{Installation, InstalledFiles, Version};
use serde_json::Value;

use super::{request, targets, wait};
use crate::{error::Error, files, package, runner};

/// Newer than every real version.
const DAMAGED: Version = Version::new(9999, 0, 0);

pub(super) fn check(
    root: &Path,
    bundle: &Path,
    args: &[impl AsRef<OsStr>],
    data: &Path,
    devtools: u16,
) -> Result<(), Error> {
    let installation = install(root, bundle)?;
    let program = installation.launcher();
    let start = |source| Error::Start {
        program: program.display().to_string(),
        source,
    };
    let status = Command::new(&program)
        .args(args)
        .arg(format!("--remote-debugging-port={devtools}"))
        .arg("about:blank")
        .env("MEOW_DATA", data)
        .status()
        .map_err(start)?;
    if !status.success() {
        return Err(Error::Smoke(format!("the launcher, but got {status}")));
    }
    let tab = wait("the version before the damaged one", || {
        let targets = targets(devtools);
        targets
            .iter()
            .find(|target| target["url"] == "meow://ui/index.html")?;
        let tab = targets
            .iter()
            .find(|target| target["url"] == "about:blank")?;
        tab["id"].as_str().map(str::to_owned)
    })?;
    let state: Option<Value> = fs::read(installation.launcher().with_file_name("state.json"))
        .ok()
        .and_then(|state| serde_json::from_slice(&state).ok());
    let has_returned = state
        .as_ref()
        .and_then(|state| state.get("rejected"))
        .is_some_and(|rejected| *rejected == DAMAGED.to_string());
    wait("the end of the tab", || {
        request(devtools, &format!("/json/close/{tab}"))
    })?;
    wait("the end of the installed Meow", || {
        installation
            .is_running()
            .is_ok_and(|running| !running)
            .then_some(())
    })?;
    if has_returned {
        Ok(())
    } else {
        Err(Error::Smoke("a rejected version".to_owned()))
    }
}

/// Moves `bundle` into an installation that is about to switch to a damaged version.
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
    add_damaged(&installation, &version)?;
    Ok(installation)
}

/// Offers a version for the next start whose program ends right away.
fn add_damaged(installation: &Installation, working: &Version) -> Result<(), Error> {
    let folder = installation.version_folder(&DAMAGED);
    files::create_folder(&folder)?;
    if cfg!(windows) {
        files::copy(
            &installation.browser(working),
            &installation.browser(&DAMAGED),
        )?;
        files::write(&folder.join("meow.dll"), "damaged")?;
    }
    installation.complete(&DAMAGED, &InstalledFiles::new())?;
    installation.activate(&DAMAGED)?;
    Ok(())
}
