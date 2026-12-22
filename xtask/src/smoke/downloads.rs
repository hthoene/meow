//! Downloads a harmless file at once, and one that can harm the computer only after the user agreed.

use std::path::Path;

use serde_json::json;

use super::{
    DOWNLOAD, Start,
    page::evaluate,
    profiles::{INTERFACE, send, target},
    supervise, wait, wait_for_end,
};
use crate::{error::Error, files};

const MENU: &str = "meow://ui/downloads-menu.html";
const HARMLESS: &str = "timetable.txt";
/// Chromium knows different types on each system.
const DANGEROUS: &str = if cfg!(windows) {
    "planner.exe"
} else if cfg!(target_os = "macos") {
    "planner.pkg"
} else {
    "planner.deb"
};
const IS_WAITING: &str = "document.querySelector('#downloads[data-attention]') !== null";
/// The file is there before Chromium is done with it. Until then, Meow asks before it closes.
const IS_DONE: &str = "document.querySelector('#downloads:not([data-attention], [hidden]) \
    #download-progress[hidden]') !== null";
/// The newest download is the first one, and its last button keeps the file.
const KEEP: &str = "[...document.querySelectorAll('#list > :first-child button')].at(-1)";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let data = start.data.join("downloads");
    let folder = data.join("files");
    files::create_folder(&folder)?;
    let start = Start {
        data: &data,
        ..*start
    };
    // Chromium asks the user before one page downloads several files on its own.
    let [first, second] = ["first", "second"].map(|name| format!("{address}/{name}"));
    let meow = start.meow(&[first.clone(), second.clone()])?;
    supervise(meow, |meow| {
        for page in [&first, &second] {
            wait(page, || target(&start, page))?;
        }
        let settings = json!({ "folder": folder, "ask": false, "button": "automatic" });
        send(
            &start,
            &json!({ "type": "setDownloadSettings", "settings": settings }),
        )?;
        download(&start, &first, HARMLESS)?;
        wait_for_file(&folder, HARMLESS)?;
        download(&start, &second, DANGEROUS)?;
        wait_until(&start, "the question about a dangerous file", IS_WAITING)?;
        if folder.join(DANGEROUS).exists() {
            return Err(Error::Smoke("an answer before a dangerous file".to_owned()));
        }
        keep(&start)?;
        wait_for_file(&folder, DANGEROUS)?;
        wait_until(&start, "the end of the downloads", IS_DONE)?;
        send(&start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}

fn download(start: &Start<'_>, page: &str, name: &str) -> Result<(), Error> {
    let script = format!("location.href = '{DOWNLOAD}{name}'; true");
    wait(name, || {
        evaluate(start.devtools, &target(start, page)?, &script).map(drop)
    })
}

/// The condition is about the interface.
fn wait_until(start: &Start<'_>, name: &str, condition: &str) -> Result<(), Error> {
    wait(name, || {
        let interface = target(start, INTERFACE)?;
        (evaluate(start.devtools, &interface, condition)? == true).then_some(())
    })
}

fn wait_for_file(folder: &Path, name: &str) -> Result<(), Error> {
    wait(&format!("the file {name}"), || {
        folder.join(name).exists().then_some(())
    })
}

fn keep(start: &Start<'_>) -> Result<(), Error> {
    let anchor = json!({ "button": { "x": 400, "y": 40, "width": 30, "height": 30 } });
    send(
        start,
        &json!({ "type": "openMenu", "menu": "downloads", "anchor": anchor }),
    )?;
    let click = format!("{{ const keep = {KEEP}; keep?.click(); Boolean(keep) }}");
    wait("the button that keeps the file", || {
        let menu = target(start, MENU)?;
        (evaluate(start.devtools, &menu, &click)? == true).then_some(())
    })
}
