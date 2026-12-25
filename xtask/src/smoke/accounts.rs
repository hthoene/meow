//! Uses three accounts of one website, of which two share a place, and starts again. A cookie tells whether an
//! account still has what it stored and nothing of the others.

use serde_json::{Value, json};

use super::{
    SET_COOKIE, SHOW_COOKIE, Start,
    profiles::{expect, send},
    supervise, wait_for_end,
};
use crate::error::Error;

/// The second tab of the program, and the accounts in the order in which they appear.
const TAB: u32 = 2;
const SECOND: u32 = 2;
const THIRD: u32 = 3;

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    if cfg!(target_os = "macos") {
        // Meow offers no accounts there.
        return Ok(());
    }
    let first = format!("{address}{SET_COOKIE}");
    let signs_in = format!("{address}{SET_COOKIE}?accounts");
    let page = format!("{address}{SHOW_COOKIE}?accounts");
    let (with_cookie, without_cookie) = (format!("{page}#meow=1"), format!("{page}#none"));
    let change = |command: &Value| send(start, &json!({ "type": "accounts", "command": command }));
    let choose = |account: u32| change(&json!({ "type": "use", "tab": TAB, "account": account }));

    let meow = start.meow(&[first.clone(), page.clone()])?;
    supervise(meow, |meow| {
        expect(start, &format!("{first}#meow=1"))?;
        send(start, &json!({ "type": "activateTab", "id": TAB }))?;
        expect(start, &with_cookie)?;
        change(&json!({ "type": "add", "tab": TAB, "name": "Second", "first": "First" }))?;
        expect(start, &without_cookie)?;
        for address in [&signs_in, &page] {
            let navigate = json!({ "type": "navigate", "id": TAB, "input": address });
            send(start, &navigate)?;
            expect(start, &format!("{address}#meow=1"))?;
        }
        change(&json!({ "type": "add", "tab": TAB, "name": "Third" }))?;
        expect(start, &without_cookie)?;
        choose(SECOND)?;
        expect(start, &with_cookie)?;
        send(start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })?;

    let meow = start.meow(&[])?;
    supervise(meow, |meow| {
        expect(start, &with_cookie)?;
        choose(THIRD)?;
        expect(start, &without_cookie)?;
        choose(SECOND)?;
        expect(start, &with_cookie)?;
        send(start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}
