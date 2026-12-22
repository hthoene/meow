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

/// The button in the interface that switches the extension on.
const QUESTION: &str = "document.querySelector('#extension-questions [data-variant=primary]')";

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
            let folder = data.join("profiles/External Extensions");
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
    wait("a question about an extension that is switched off", || {
        let is_asked = run(devtools, &asks())? == true;
        (is_asked && !is_running(devtools)).then_some(())
    })?;
    wait("a click on the answer", || {
        run(devtools, &format!("{QUESTION}.click()"))
    })?;
    let is_shown = format!("{} && {QUESTION} === null", is_shown());
    wait("the extension after the user agreed", || {
        (is_running(devtools) && run(devtools, &is_shown)? == true).then_some(())
    })?;
    switch(devtools, false)?;
    wait("the extension to stop", || {
        let is_shown = run(devtools, &is_shown)? == true;
        (!is_shown && !is_running(devtools)).then_some(())
    })?;
    switch(devtools, true)?;
    wait("the extension to start again", || {
        (is_running(devtools) && run(devtools, &is_shown)? == true).then_some(())
    })
}

/// Whether an interface shows the extension, which it only does while the extension is switched on.
pub(super) fn is_shown() -> String {
    format!("document.querySelector('[data-extension={ID}]') !== null")
}

/// Whether an interface asks about the extension.
pub(super) fn asks() -> String {
    format!("{QUESTION} !== null")
}

fn switch(devtools: u16, enabled: bool) -> Result<(), Error> {
    let command = json!({ "type": "setExtensionEnabled", "id": ID, "enabled": enabled });
    let command = format!("meow.send({})", Value::from(command.to_string()));
    wait("the command to switch the extension", || {
        run(devtools, &command)
    })
    .map(drop)
}

/// A page of the extension, which can use its storage.
pub(super) fn page() -> String {
    format!("chrome-extension://{ID}/manifest.json")
}

pub(super) fn store(devtools: u16) -> Result<(), Error> {
    wait("the storage of the extension", || {
        let store = "chrome.storage.local.set({ kept: 1 }, () => { globalThis.isStored = true }), \
                     globalThis.isStored === true";
        (run_in(devtools, &page(), store)? == true).then_some(())
    })
}

/// The extension is still switched on and has its data.
pub(super) fn check_kept(devtools: u16) -> Result<(), Error> {
    wait("the extension and its data after a restart", || {
        let load = "chrome.storage.local.get(all => { globalThis.kept = all.kept }), \
                    globalThis.kept === 1";
        let is_kept = run_in(devtools, &page(), load)? == true;
        (is_kept && run(devtools, &is_shown())? == true).then_some(())
    })
}

fn run(devtools: u16, expression: &str) -> Option<Value> {
    run_in(devtools, "meow://ui/index.html", expression)
}

fn run_in(devtools: u16, address: &str, expression: &str) -> Option<Value> {
    let targets = targets(devtools);
    let target = targets.iter().find(|target| target["url"] == address)?;
    page::evaluate(devtools, target, expression)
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
