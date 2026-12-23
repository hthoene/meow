//! Closes a window with two tabs and starts again: both have to return, but only the visible one with its
//! page. The other one loads once it is shown. The visible page is a bookmark, which returns too.

use serde_json::json;

use super::{
    Start,
    page::evaluate,
    profiles::{INTERFACE, send, target},
    supervise, wait, wait_for_end,
};
use crate::error::Error;

/// Both tabs belong to one website, so they form a group, whose head is no tab.
pub(super) const TABS: &str = "document.querySelectorAll('.meow-tab-close').length";
pub(super) const SHOW_SECOND: &str =
    "document.querySelectorAll('.meow-tab-close')[1].previousElementSibling.click(); true";

const BOOKMARKS: &str = "meow://ui/bookmarks-menu.html";
const HAS_FORM: &str = "document.querySelector('.meow-bookmark-form') !== null";
const IS_SAVED: &str = "document.querySelector('#bookmarks[data-on]') !== null";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let [sleeping, visible] = ["sleeping", "visible"].map(|name| format!("{address}/{name}"));
    let meow = start.meow(&[visible.clone(), sleeping.clone()])?;
    supervise(meow, |meow| {
        for page in [&visible, &sleeping] {
            wait(page, || target(start, page))?;
        }
        save_visible_page(start)?;
        send(start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })?;

    let meow = start.meow(&[])?;
    supervise(meow, |meow| {
        wait("the visible tab of the last time", || {
            target(start, &visible)
        })?;
        wait("both tabs of the last time", || {
            let interface = target(start, INTERFACE)?;
            (evaluate(start.devtools, &interface, TABS)? == 2).then_some(())
        })?;
        wait_for_star(start)?;
        if target(start, &sleeping).is_some() {
            return Err(Error::Smoke("no page for a tab nobody looks at".to_owned()));
        }
        wait("the interface", || {
            let interface = target(start, INTERFACE)?;
            evaluate(start.devtools, &interface, SHOW_SECOND)
        })?;
        wait("the page of the other tab", || target(start, &sleeping))?;
        send(start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}

fn save_visible_page(start: &Start<'_>) -> Result<(), Error> {
    let anchor = json!({ "button": { "x": 400, "y": 40, "width": 30, "height": 30 } });
    let menu = json!({ "type": "openMenu", "topic": { "type": "visiblePage" }, "anchor": anchor });
    send(start, &json!({ "type": "bookmarks", "command": menu }))?;
    wait("the form for the new bookmark", || {
        let menu = target(start, BOOKMARKS)?;
        (evaluate(start.devtools, &menu, HAS_FORM)? == true).then_some(())
    })?;
    wait_for_star(start)
}

fn wait_for_star(start: &Start<'_>) -> Result<(), Error> {
    wait("the star of a saved page", || {
        let interface = target(start, INTERFACE)?;
        (evaluate(start.devtools, &interface, IS_SAVED)? == true).then_some(())
    })
}
