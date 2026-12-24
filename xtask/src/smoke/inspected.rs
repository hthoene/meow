//! Opens the developer tools of a page and closes them, which has to leave the page alone. Afterwards the
//! history must not contain pages of Meow. The first page is a file, which is how other programs hand
//! something over.

use serde_json::{Value, json};

use super::{
    Start,
    page::evaluate,
    profiles::{expect, send, target},
    request, supervise, targets, wait, wait_for_end,
};
use crate::{error::Error, files};

const FILE: &str = "a page.html";
/// May open the developer tools of every page.
const INSPECT: &str = "chrome://inspect";
const SETTINGS: &str = "meow://settings/";
const HISTORY: &str = "chrome://history/";
/// The addresses of all entries. Fails while the page is still looking for them.
const ENTRIES: &str = "(() => {
    const list = document.querySelector('history-app').shadowRoot.querySelector('history-list');
    const items = [...list.shadowRoot.querySelectorAll('history-item')];
    return items.map(({ item }) => item.url).join(' ');
})()";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let file = start.data.join(FILE);
    files::write(&file, "<!doctype html>")?;
    let page = format!("{address}/inspected");
    let meow = start.meow(&[file.display().to_string(), page.clone(), INSPECT.to_owned()])?;
    supervise(meow, |meow| {
        wait("a file", || starting_with(start, "file:///"))?;
        wait_for_page(start, &page)?;
        inspect(start, &page)?;

        send(
            start,
            &json!({ "type": "openSettings", "place": "anywhere" }),
        )?;
        expect(start, SETTINGS)?;
        let mut second = start.meow(&[HISTORY.to_owned()])?;
        wait_for_end(&mut second)?;
        let entries = wait("the visited page in the history", || {
            let entries = evaluate(start.devtools, &target(start, HISTORY)?, ENTRIES)?;
            let entries = entries.as_str()?.to_owned();
            entries.contains(&page).then_some(entries)
        })?;
        if entries.contains("meow://") {
            return Err(Error::Smoke("no page of Meow in the history".to_owned()));
        }
        send(start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}

/// Tabs show their address before their page is there. Until then, scripts run in an empty page that goes
/// away, the developer tools of the page do not open, and the history does not contain it.
pub(super) fn wait_for_page(start: &Start<'_>, page: &str) -> Result<(), Error> {
    let is_loaded = format!("location.href === '{page}' && document.readyState === 'complete'");
    wait("the loaded page", || {
        let target = target(start, page)?;
        (evaluate(start.devtools, &target, &is_loaded)? == true).then_some(())
    })
}

fn inspect(start: &Start<'_>, page: &str) -> Result<(), Error> {
    const TOOLS: &str = "devtools://";
    let tools = wait("the developer tools", || {
        if let Some(tools) = starting_with(start, TOOLS) {
            return Some(tools);
        }
        let id = target(start, page)?;
        // The list of pages ignores requests until it knows the page, and forgets all of them while it
        // does not have the focus. Asking again does not open a second window.
        let command = format!(
            "chrome.send('set-focus', [true]); chrome.send('inspect', ['local', {}]); true",
            id.get("id")?
        );
        evaluate(start.devtools, &starting_with(start, INSPECT)?, &command);
        None
    })?;
    let id = tools.get("id").and_then(Value::as_str).unwrap_or_default();
    request(start.devtools, &format!("/json/close/{id}"));
    wait("the end of the developer tools", || {
        starting_with(start, TOOLS).is_none().then_some(())
    })?;
    expect(start, page)
}

pub(super) fn starting_with(start: &Start<'_>, address: &str) -> Option<Value> {
    let mut targets = targets(start.devtools).into_iter();
    targets.find(|target| {
        let url = target.get("url").and_then(Value::as_str);
        url.is_some_and(|url| url.starts_with(address))
    })
}
