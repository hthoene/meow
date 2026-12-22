//! Closes a window with two tabs and starts again: both have to return, but only the visible one with its
//! page. The other one loads once it is shown.

use serde_json::json;

use super::{
    Start,
    page::evaluate,
    profiles::{INTERFACE, send, target},
    supervise, wait, wait_for_end,
};
use crate::{error::Error, files};

/// Both tabs belong to one website, so they form a group, whose head is no tab.
pub(super) const TABS: &str = "document.querySelectorAll('.meow-tab-close').length";
pub(super) const SHOW_SECOND: &str =
    "document.querySelectorAll('.meow-tab-close')[1].previousElementSibling.click(); true";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let data = start.data.join("tabs");
    files::create_folder(&data)?;
    let start = Start {
        data: &data,
        ..*start
    };
    let [sleeping, visible] = ["sleeping", "visible"].map(|name| format!("{address}/{name}"));
    let meow = start.meow(&[visible.clone(), sleeping.clone()])?;
    supervise(meow, |meow| {
        for page in [&visible, &sleeping] {
            wait(page, || target(&start, page))?;
        }
        send(&start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })?;

    let meow = start.meow(&[])?;
    supervise(meow, |meow| {
        wait("the visible tab of the last time", || {
            target(&start, &visible)
        })?;
        wait("both tabs of the last time", || {
            let interface = target(&start, INTERFACE)?;
            (evaluate(start.devtools, &interface, TABS)? == 2).then_some(())
        })?;
        if target(&start, &sleeping).is_some() {
            return Err(Error::Smoke("no page for a tab nobody looks at".to_owned()));
        }
        wait("the interface", || {
            let interface = target(&start, INTERFACE)?;
            evaluate(start.devtools, &interface, SHOW_SECOND)
        })?;
        wait("the page of the other tab", || target(&start, &sleeping))?;
        send(&start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}
