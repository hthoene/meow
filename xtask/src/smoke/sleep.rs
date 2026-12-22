//! Ends the page of a tab in the way the engine does. The tab has to stay and load again once it is shown,
//! which depends on a feature of Chromium that Meow switches on.

use serde_json::json;

use super::{
    Start,
    page::evaluate,
    profiles::{INTERFACE, send, target},
    supervise, wait, wait_for_end,
};
use crate::{error::Error, files};

/// May use the interface for tabs.
const PAGE: &str = "chrome://bookmarks/strings.m.js";
/// Chromium refuses a tab that already sleeps, so another attempt leaves it out.
const SLEEP: &str = "chrome.tabs.query({}).then((tabs) => Promise.all(tabs
    .filter((tab) => tab.url.includes('/sleeping'))
    .map((tab) => tab.discarded ? tab : chrome.tabs.discard(tab.id))))
    .then((tabs) => tabs.length === 2 && tabs.every((tab) => tab.discarded))";
const TABS: &str = "document.querySelectorAll('[role=tab]').length";
const SHOW_SECOND: &str = "document.querySelectorAll('[role=tab]')[1].click(); true";
const IS_SHOWN: &str = "document.visibilityState === 'visible'
    && performance.getEntriesByType('navigation')[0].responseStatus === 200";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let data = start.data.join("sleep");
    files::create_folder(&data)?;
    let start = Start {
        data: &data,
        ..*start
    };
    let [visible, first, second] =
        ["visible", "sleeping-1", "sleeping-2"].map(|name| format!("{address}/{name}"));
    let meow = start.meow(&[
        visible.clone(),
        first.clone(),
        second.clone(),
        PAGE.to_owned(),
    ])?;
    supervise(meow, |meow| {
        for page in [&visible, &first, &second] {
            wait(page, || target(&start, page))?;
        }
        wait("two tabs without a page", || {
            let page = target(&start, PAGE)?;
            let slept = evaluate(start.devtools, &page, SLEEP)?;
            slept.as_bool()?.then_some(())
        })?;
        wait("the tabs that sleep", || {
            let interface = target(&start, INTERFACE)?;
            (evaluate(start.devtools, &interface, TABS)? == 4).then_some(())
        })?;
        wait("the interface", || {
            let interface = target(&start, INTERFACE)?;
            evaluate(start.devtools, &interface, SHOW_SECOND)
        })?;
        wait("the page of the tab that woke up", || {
            let page = target(&start, &first)?;
            let is_shown = evaluate(start.devtools, &page, IS_SHOWN)?;
            is_shown.as_bool()?.then_some(())
        })?;
        // The other one still sleeps.
        send(&start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}
