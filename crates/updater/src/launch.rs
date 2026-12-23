//! What happens between the click on Meow and the start of the browser.

use std::{
    ffi::{OsStr, OsString},
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

use semver::Version;

use crate::{error::Error, files, installation::Installation};

/// Waits until the running browser has ended, then starts Meow.
pub(crate) const AFTER_EXIT: &str = "--meow-after-exit";
/// Windows starts the launcher with this and an address. Nothing in the address can become an option, not
/// even with a quotation mark that ends the argument early: everything behind this is one address.
pub(crate) const OPEN: &str = "--meow-open";
/// Tells the browser and Chromium that no options follow.
const ONLY_ADDRESSES: &str = "--";
/// Used by the installer after copying the files of a version.
const ACTIVATE: &str = "--meow-activate";
/// Used by the installer. Succeeds if no browser is running.
const CHECK_CLOSED: &str = "--meow-check-closed";

/// A single crash can have a cause that has nothing to do with the new version.
const ATTEMPTS: u32 = 2;
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const MAX_EXIT_TIME: Duration = Duration::from_secs(30);
/// Long, because virus scanners read a new engine completely at its first start.
const MAX_START_TIME: Duration = Duration::from_secs(90);

/// Runs the launcher that `executable` is, and tells whether it succeeded.
pub fn run_launcher(executable: &Path, args: &[OsString]) -> Result<bool, Error> {
    let installation = Installation::at(executable.parent().ok_or(Error::Usage)?);
    match args {
        [command, version] if command == ACTIVATE => {
            let version = version
                .to_str()
                .and_then(|version| Version::parse(version).ok())
                .ok_or(Error::Usage)?;
            installation.activate(&version)?;
            // Meow works without it, and tries it again at every start.
            if let Err(error) = installation.register() {
                tracing::warn!(%error, "Meow cannot be chosen for links yet");
            }
        }
        [command] if command == CHECK_CLOSED => {
            let is_closed = !installation.is_running()?;
            if is_closed && let Err(error) = installation.prepare_uninstall() {
                tracing::warn!(%error, "something stays behind in the settings of the system");
            }
            return Ok(is_closed);
        }
        [command, address @ ..] if command == OPEN => {
            launch(&installation, &only_address(address))?;
        }
        [command, args @ ..] if command == AFTER_EXIT => {
            wait_for_exit(&installation)?;
            launch(&installation, args)?;
        }
        args => launch(&installation, args)?,
    }
    Ok(true)
}

/// Starts the browser and switches to a downloaded version before. Returns to the previous version if
/// the new one fails.
pub fn launch(installation: &Installation, args: &[impl AsRef<OsStr>]) -> Result<(), Error> {
    let state = installation.state()?;
    if state.is_settled() {
        return start_settled(installation, &state.current, args);
    }
    // Someone else is switching, or a browser is running that gets the arguments.
    let turn = files::try_lock(&installation.launch_lock())?;
    if turn.is_none() || installation.is_running()? {
        return start(installation, &state.current, args).map(drop);
    }
    for _ in 0..ATTEMPTS {
        let state = installation.change_state(|state| {
            state.prepare_start();
            if !installation.is_complete(&state.current) {
                state.roll_back();
            }
        })?;
        if state.is_settled() {
            return start_settled(installation, &state.current, args);
        }
        let browser = start(installation, &state.current, args);
        match browser.and_then(|browser| watch(installation, browser)) {
            Ok(true) => return Ok(()),
            Ok(false) => tracing::warn!("the new version ended before it was usable"),
            Err(error) => {
                tracing::warn!(%error, "the new version does not start");
                break;
            }
        }
    }
    let state = installation.change_state(|state| {
        state.roll_back();
    })?;
    start(installation, &state.current, args).map(drop)
}

fn only_address(parts: &[OsString]) -> [OsString; 2] {
    [ONLY_ADDRESSES.into(), parts.join(OsStr::new(" "))]
}

fn start_settled(
    installation: &Installation,
    version: &Version,
    args: &[impl AsRef<OsStr>],
) -> Result<(), Error> {
    let Err(error) = start(installation, version, args) else {
        return Ok(());
    };
    let mut has_previous = false;
    let state = installation.change_state(|state| has_previous = state.roll_back())?;
    if has_previous {
        start(installation, &state.current, args).map(drop)
    } else {
        Err(error)
    }
}

fn start(
    installation: &Installation,
    version: &Version,
    args: &[impl AsRef<OsStr>],
) -> Result<Child, Error> {
    Command::new(installation.browser(version))
        .args(args)
        .spawn()
        .map_err(|source| Error::Start {
            version: version.clone(),
            source,
        })
}

/// Waits until a new version confirms that it works, and returns whether it did not crash. Closing it early is no failure, it gets another
/// chance at the next start.
fn watch(installation: &Installation, mut browser: Child) -> Result<bool, Error> {
    let start = Instant::now();
    loop {
        // Asked first: a browser that confirms and ends right after that has worked.
        let ended = browser.try_wait().ok().flatten();
        // A virus scanner can make the file unreadable for a moment, which says nothing about the browser.
        if installation.state().is_ok_and(|state| state.is_settled()) {
            return Ok(true);
        }
        if let Some(status) = ended {
            return Ok(status.success());
        }
        if start.elapsed() > MAX_START_TIME {
            if let Err(error) = browser.kill().and_then(|()| browser.wait()) {
                tracing::warn!(%error, "cannot end a version that hangs");
            }
            return Err(Error::Hangs);
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn wait_for_exit(installation: &Installation) -> Result<(), Error> {
    let start = Instant::now();
    while installation.is_running()? && start.elapsed() < MAX_EXIT_TIME {
        thread::sleep(POLL_INTERVAL);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_from_another_program_cannot_contain_options() {
        let parts = ["https://a.example/", "--no-sandbox", "x"].map(OsString::from);
        let expected = ["--", "https://a.example/ --no-sandbox x"].map(OsString::from);
        assert_eq!(only_address(&parts), expected);
    }
}
