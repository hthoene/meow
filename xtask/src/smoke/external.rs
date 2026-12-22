//! An extension that another program adds. It has to stay off until the user agrees, and switching it
//! relies on a page of Chromium that an update could change.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{page, targets, wait};
use crate::{error::Error, files, runner};

/// Belongs to the key that signed `external-extension.crx`, which packs the folder of that name.
const ID: &str = "glkkcmfcnfkeekclhphpckaclnkjjacp";
const VERSION: &str = "1.0";
/// Chrome of the same user reads it too, so the entry exists only as long as the check runs.
const REGISTRY: &str = r"HKCU\Software\Google\Chrome\Extensions";

/// The entry with which a program adds the extension.
pub(super) struct Entry {
    root: PathBuf,
}

impl Entry {
    /// Has to exist before Meow starts, because Chromium looks for files only then.
    pub(super) fn create(root: &Path, data: &Path) -> Result<Self, Error> {
        let package = root.join("xtask/fixtures/external-extension.crx");
        let package = package.display().to_string();
        let entry = Self {
            root: root.to_owned(),
        };
        if cfg!(windows) {
            for (name, value) in [("path", package.as_str()), ("version", VERSION)] {
                let key = format!(r"{REGISTRY}\{ID}");
                runner::run(root, "reg", &["add", &key, "/v", name, "/d", value, "/f"])?;
            }
        } else {
            let folder = data.join("profile/External Extensions");
            files::create_folder(&folder)?;
            let content = json!({ "external_crx": package, "external_version": VERSION });
            files::write(&folder.join(format!("{ID}.json")), content.to_string())?;
        }
        Ok(entry)
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        if cfg!(windows) {
            let key = format!(r"{REGISTRY}\{ID}");
            // Nothing is left to remove if it was not created.
            drop(runner::run(&self.root, "reg", &["delete", &key, "/f"]));
        }
    }
}

pub(super) fn check(devtools: u16) -> Result<(), Error> {
    let question = "document.querySelector('.meow-question [data-variant=primary]')";
    wait("a question about an extension that is switched off", || {
        let asks = run(devtools, &format!("{question} !== null"))? == true;
        (asks && !is_running(devtools)).then_some(())
    })?;
    wait("a click on the answer", || {
        run(devtools, &format!("{question}.click()"))
    })?;
    let is_shown =
        format!("document.querySelector('[data-extension={ID}]') !== null && {question} === null");
    wait("the extension after the user agreed", || {
        (is_running(devtools) && run(devtools, &is_shown)? == true).then_some(())
    })?;
    let command = json!({ "type": "setExtensionEnabled", "id": ID, "enabled": false }).to_string();
    let command = format!("meow.send({})", Value::from(command));
    wait("the command to switch the extension off", || {
        run(devtools, &command)
    })?;
    wait("the extension to stop", || {
        let is_shown = run(devtools, &is_shown)? == true;
        (!is_shown && !is_running(devtools)).then_some(())
    })
}

fn run(devtools: u16, expression: &str) -> Option<Value> {
    let targets = targets(devtools);
    let interface = targets
        .iter()
        .find(|target| target["url"] == "meow://ui/index.html")?;
    page::evaluate(devtools, interface, expression)
}

fn is_running(devtools: u16) -> bool {
    let origin = format!("chrome-extension://{ID}/");
    let is_own = |target: &Value| {
        target["url"]
            .as_str()
            .is_some_and(|address| address.starts_with(&origin))
    };
    targets(devtools).iter().any(is_own)
}
