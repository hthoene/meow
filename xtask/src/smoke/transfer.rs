//! Moves a tab to a new window. Its page has to stay the same one, also after the window that it left closes.

use serde_json::json;

use super::{
    Start, close,
    inspected::wait_for_page,
    page::evaluate,
    profiles::{send, target, wait_for_windows},
    supervise, wait, wait_for_end,
};
use crate::error::Error;

const MARK: &str = "window.isMarked = true";
const IS_MARKED: &str = "window.isMarked === true && document.visibilityState === 'visible'";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let [moving, staying] = ["moving", "staying"].map(|name| format!("{address}/{name}"));
    let meow = start.meow(&[moving.clone(), staying.clone()])?;
    supervise(meow, |meow| {
        wait_for_page(start, &moving)?;
        wait("the other page", || target(start, &staying))?;
        let expect = |script: &str| {
            wait("the page of the tab that moves", || {
                let page = target(start, &moving)?;
                (evaluate(start.devtools, &page, script)? == true).then_some(())
            })
        };
        expect(MARK)?;
        // The first tab of the program.
        let leave = json!({ "type": "move", "id": 1, "window": null });
        send(start, &json!({ "type": "transfer", "command": leave }))?;
        wait_for_windows(start, 2)?;
        expect(IS_MARKED)?;
        close(start.devtools, "url", &staying)?;
        wait_for_windows(start, 1)?;
        expect(IS_MARKED)?;
        close(start.devtools, "url", &moving)?;
        wait_for_end(meow)
    })
}
