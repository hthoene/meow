//! Tells Windows that an installation contains a browser. Users can then choose it for links and HTML
//! files. This belongs to one user, like the installation.
//!
//! Updates do not pass through the installer, so the browser does this itself at every start. The
//! installer only marks what it removes again.

use std::{
    io::Result,
    path::{Path, PathBuf},
};

use windows_registry::{CURRENT_USER, Key};

/// The name in the list of browsers.
const NAME: &str = "Meow";
const BROWSER: &str = r"Software\Clients\StartMenuInternet\Meow";
/// What Windows remembers when the user chooses Meow.
const PROGRAM: &str = "MeowHTML";
const PROGRAMS: &str = r"Software\Classes";
const LIST: &str = r"Software\RegisteredApplications";

const SCHEMES: [&str; 2] = ["http", "https"];
const FILES: [&str; 5] = [".htm", ".html", ".shtml", ".xht", ".xhtml"];

/// A value of the installers that remove the registration on their own.
const HAS_UNINSTALLER: &str = "HasUninstaller";

/// Whether this launcher is not registered yet. Another installation keeps its registration as long as
/// it exists.
pub(crate) fn is_due(launcher: &Path) -> bool {
    registered_command().is_none_or(|registered| {
        registered != command(launcher) && !program_of(&registered).exists()
    })
}

pub(crate) fn register(launcher: &Path) -> Result<()> {
    let icon = format!("{},0", launcher.display());

    let browser = CURRENT_USER.create(BROWSER)?;
    browser.set_string("", NAME)?;
    browser.create("DefaultIcon")?.set_string("", &icon)?;
    let start = format!("\"{}\"", launcher.display());
    browser
        .create(r"shell\open\command")?
        .set_string("", start)?;
    let capabilities = browser.create("Capabilities")?;
    describe(&capabilities, &icon)?;
    let schemes = capabilities.create("URLAssociations")?;
    for scheme in SCHEMES {
        schemes.set_string(scheme, PROGRAM)?;
    }
    let files = capabilities.create("FileAssociations")?;
    for file in FILES {
        files.set_string(file, PROGRAM)?;
    }
    let list = CURRENT_USER.create(LIST)?;
    list.set_string(NAME, format!(r"{BROWSER}\Capabilities"))?;

    let program = CURRENT_USER.create(program_key())?;
    program.set_string("", "HTML")?;
    program.set_string("URL Protocol", "")?;
    describe(&program.create("Application")?, &icon)?;
    program.create("DefaultIcon")?.set_string("", &icon)?;
    // Written last, because it tells whether the rest is complete.
    program
        .create(r"shell\open\command")?
        .set_string("", command(launcher))?;
    Ok(())
}

/// Windows shows this next to the choice. The words are the same in every language.
fn describe(key: &Key, icon: &str) -> Result<()> {
    key.set_string("ApplicationName", NAME)?;
    key.set_string("ApplicationDescription", "Browser")?;
    key.set_string("ApplicationIcon", icon)?;
    key.set_string("AppUserModelID", "Meow.Meow")?;
    Ok(())
}

/// Removes what [`register`] wrote, unless the uninstaller of this installation does that. Older ones
/// do not know about it.
pub(crate) fn remove_for_old_uninstaller(launcher: &Path) -> Result<()> {
    let browser = CURRENT_USER.open(BROWSER);
    let has_uninstaller = browser.is_ok_and(|browser| browser.get_u32(HAS_UNINSTALLER).is_ok());
    if has_uninstaller || registered_command() != Some(command(launcher)) {
        return Ok(());
    }
    CURRENT_USER.create(LIST)?.remove_value(NAME)?;
    CURRENT_USER.remove_tree(BROWSER)?;
    CURRENT_USER.remove_tree(program_key())?;
    Ok(())
}

fn program_key() -> String {
    format!(r"{PROGRAMS}\{PROGRAM}")
}

fn registered_command() -> Option<String> {
    let key = format!(r"{}\shell\open\command", program_key());
    CURRENT_USER.open(key).ok()?.get_string("").ok()
}

fn command(launcher: &Path) -> String {
    format!("\"{}\" {} \"%1\"", launcher.display(), crate::launch::OPEN)
}

fn program_of(command: &str) -> PathBuf {
    command.split('"').nth(1).unwrap_or_default().into()
}
