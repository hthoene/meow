//! Uses three accounts of one website, of which two share a place, and starts again. A cookie tells whether an
//! account still has what it stored and nothing of the others.

use std::fs;

use serde_json::{Value, json};

use super::{
    SET_COOKIE, SHOW_COOKIE, Start,
    profiles::{expect, send},
    supervise, wait, wait_for_end,
};
use crate::error::Error;

/// The second tab of the program.
const TAB: u32 = 2;
const SECOND: &str = "Second";
const THIRD: &str = "Third";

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
    let choose = |name: &str| {
        let account = account(start, name)?;
        change(&json!({ "type": "use", "tab": TAB, "account": account }))
    };

    let meow = start.meow(&[first.clone(), page.clone()])?;
    supervise(meow, |meow| {
        expect(start, &format!("{first}#meow=1"))?;
        send(start, &json!({ "type": "activateTab", "id": TAB }))?;
        expect(start, &with_cookie)?;
        change(&json!({ "type": "add", "tab": TAB, "name": SECOND, "first": "First" }))?;
        expect(start, &without_cookie)?;
        for address in [&signs_in, &page] {
            let navigate = json!({ "type": "navigate", "id": TAB, "input": address });
            send(start, &navigate)?;
            expect(start, &format!("{address}#meow=1"))?;
        }
        change(&json!({ "type": "add", "tab": TAB, "name": THIRD }))?;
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

/// Finds the number of an account that is not the first one of its website. Meow chooses it.
fn account(start: &Start<'_>, name: &str) -> Result<Value, Error> {
    let list = start.data.join("profiles/profile-1/Meow/accounts.json");
    wait(&format!("the account {name}"), || {
        let list: Value = serde_json::from_slice(&fs::read(&list).ok()?).ok()?;
        let others = list.pointer("/websites/0/others")?.as_array()?;
        let account = others.iter().find(|account| account["name"] == *name)?;
        account.get("id").cloned()
    })
}
