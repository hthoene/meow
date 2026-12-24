//! Creates a second profile, opens both at the same time and then the first one again. A cookie tells
//! them apart. It has to outlive the restart, like extensions and their data. At last, the second one is
//! opened with the menu and deleted.

use std::path::Path;

use memchr::memmem;
use serde_json::{Value, json};

use super::{
    SET_COOKIE, SHOW_COOKIE, Start, close, external, page::evaluate, supervise, targets, wait,
    wait_for_end,
};
use crate::{error::Error, files};

pub(super) const INTERFACE: &str = "meow://ui/index.html";
const MENU: &str = "meow://ui/profile-menu.html";
/// The first tab of a new profile.
pub(super) const EMPTY: &str = "about:blank";
const SECOND: &str = "profile-2";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let meow = start.meow(&[format!("{address}{SET_COOKIE}"), external::page()])?;
    supervise(meow, |meow| {
        let first = format!("{address}{SET_COOKIE}#meow=1");
        expect(start, &first)?;
        external::store(start.devtools)?;
        close(start.devtools, "url", &external::page())?;
        send(
            start,
            &json!({ "type": "createProfile", "look": { "name": "Second" } }),
        )?;
        wait_for_windows(start, 2)?;
        check_separate(start)?;
        // Another process hands this over and ends.
        let page = format!("{address}{SHOW_COOKIE}");
        let mut second = start.meow(&["--profile=2".to_owned(), page.clone()])?;
        wait_for_end(&mut second)?;
        let page = format!("{page}#none");
        expect(start, &page)?;
        // The other profile goes on when all windows of the first one are closed.
        close(start.devtools, "url", &first)?;
        wait_for_windows(start, 1)?;
        close(start.devtools, "url", &page)?;
        close(start.devtools, "url", EMPTY)?;
        wait_for_end(meow)
    })?;
    check_shared_files(start.data)?;

    let page = format!("{address}{SHOW_COOKIE}?again");
    // Without the argument it would start with the second one, which was used last.
    let meow = start.meow(&["--profile=1".to_owned(), page.clone(), external::page()])?;
    supervise(meow, |meow| {
        let page = format!("{page}#meow=1");
        expect(start, &page)?;
        external::check_kept(start.devtools)?;
        close(start.devtools, "url", &external::page())?;
        open_with_menu(start)?;
        send(start, &json!({ "type": "deleteProfile", "id": 2 }))?;
        wait_for_windows(start, 1)?;
        close(start.devtools, "url", &page)?;
        wait_for_end(meow)
    })?;
    check_deleted(start.data)
}

/// An extension of one profile is still a question in the other one, and a setting changes only one.
fn check_separate(start: &Start<'_>) -> Result<(), Error> {
    let (runs, asks) = (external::is_shown(), external::asks());
    wait("the extension in the first profile only", || {
        let runs_in_one = windows_with(start, &runs)? == 1;
        (runs_in_one && windows_with(start, &asks)? == 1).then_some(())
    })?;
    let german = "document.documentElement.lang === 'de'";
    let appearance = json!({ "language": "de" });
    send(
        start,
        &json!({ "type": "setAppearance", "appearance": appearance }),
    )?;
    wait("another language in one profile", || {
        (windows_with(start, german)? == 1).then_some(())
    })
}

/// The number of windows whose interface fulfils a condition.
fn windows_with(start: &Start<'_>, condition: &str) -> Option<usize> {
    let targets = targets(start.devtools);
    let windows = targets.iter().filter(|target| target["url"] == INTERFACE);
    let answers = windows.map(|window| evaluate(start.devtools, window, condition));
    let answers: Option<Vec<_>> = answers.collect();
    Some(answers?.iter().filter(|answer| **answer == true).count())
}

/// Chooses the second profile in the menu of the only window.
fn open_with_menu(start: &Start<'_>) -> Result<(), Error> {
    let anchor = json!({ "button": { "x": 400, "y": 40, "width": 30, "height": 30 } });
    send(
        start,
        &json!({ "type": "openMenu", "menu": "profiles", "anchor": anchor }),
    )?;
    let entry = "document.querySelectorAll('[role=menuitemradio]')[1]";
    let run = |script: &str| evaluate(start.devtools, &target(start, MENU)?, script);
    wait("the second profile in the menu", || {
        (run(&format!("Boolean({entry})"))? == true).then_some(())
    })?;
    // The menu closes with the click, often before it can answer. The second window proves the click.
    run(&format!("{entry}.click()"));
    wait_for_windows(start, 2)?;
    wait("the end of the menu", || {
        target(start, MENU).is_none().then_some(())
    })
}

/// Sends a message of the interface.
pub(super) fn send(start: &Start<'_>, command: &Value) -> Result<(), Error> {
    let message = Value::from(command.to_string());
    let script = format!("window.meow.send({message}); true");
    wait("the interface", || {
        let interface = target(start, INTERFACE)?;
        evaluate(start.devtools, &interface, &script).map(drop)
    })
}

pub(super) fn target(start: &Start<'_>, address: &str) -> Option<Value> {
    let mut targets = targets(start.devtools).into_iter();
    targets.find(|target| target["url"] == *address)
}

pub(super) fn wait_for_windows(start: &Start<'_>, number: usize) -> Result<(), Error> {
    wait(&format!("{number} window(s)"), || {
        (count(start, INTERFACE) == number).then_some(())
    })
}

/// Neither the data of the second profile nor Chromium's entry about it may be left.
fn check_deleted(data: &Path) -> Result<(), Error> {
    let profiles = data.join("profiles");
    if profiles.join(SECOND).exists() {
        return Err(Error::Smoke("no data of a deleted profile".to_owned()));
    }
    let state = files::read_bytes(&profiles.join("Local State"))?;
    if String::from_utf8_lossy(&state).contains(SECOND) {
        return Err(Error::Smoke("no entry of a deleted profile".to_owned()));
    }
    Ok(())
}

/// Deleting or locking a profile must leave no trace of the visited websites. An update of Chromium
/// could bring a new file that all profiles share.
fn check_shared_files(folder: &Path) -> Result<(), Error> {
    let is_shared = |name: &str| !name.starts_with("profile-");
    check_absent(folder, &[SET_COOKIE, SHOW_COOKIE], is_shared)
}

/// None of the texts may be in a file or its name. `is_checked` gets the names of files and folders.
pub(super) fn check_absent(
    folder: &Path,
    texts: &[&str],
    is_checked: fn(&str) -> bool,
) -> Result<(), Error> {
    for name in files::names(folder)? {
        let path = folder.join(&name);
        let name = name.to_string_lossy();
        if !is_checked(&name) {
            continue;
        }
        let is_in_name = texts.iter().any(|text| name.contains(text));
        if !is_in_name && path.is_dir() {
            check_absent(&path, texts, is_checked)?;
        } else {
            let content = if path.is_file() {
                files::read_bytes(&path)?
            } else {
                Vec::new()
            };
            if is_in_name || texts.iter().any(|text| contains(&content, text)) {
                let name = path.display();
                return Err(Error::Smoke(format!("no visited address in {name}")));
            }
        }
    }
    Ok(())
}

/// Whether a text is there as UTF-8 or as UTF-16, which Windows and parts of Chromium use.
fn contains(content: &[u8], text: &str) -> bool {
    let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let has = |wanted: &[u8]| memmem::find(content, wanted).is_some();
    has(text.as_bytes()) || has(&wide)
}

pub(super) fn expect(start: &Start<'_>, address: &str) -> Result<(), Error> {
    wait(address, || (count(start, address) == 1).then_some(()))
}

fn count(start: &Start<'_>, address: &str) -> usize {
    let targets = targets(start.devtools);
    let found = targets.iter().filter(|target| target["url"] == *address);
    found.count()
}
