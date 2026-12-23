//! Opens a guest window beside a profile, ends it and opens another one. Cookies tell whether a guest gets
//! or leaves something. At last, nothing about the visited pages may be on the disk.

use serde_json::json;

use super::{
    SET_COOKIE, SHOW_COOKIE, Start, close,
    profiles::{EMPTY, check_absent, expect, send, wait_for_windows},
    supervise, wait_for_end,
};
use crate::error::Error;

/// Part of every address that only guests visit.
const VISITED: &str = "?guest-visited";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let profile = format!("{address}{SET_COOKIE}");
    let shows = format!("{address}{SHOW_COOKIE}{VISITED}");
    let sets = format!("{address}{SET_COOKIE}{VISITED}");
    let meow = start.meow(&["--profile=1".to_owned(), profile.clone()])?;
    supervise(meow, |meow| {
        let profile = format!("{profile}#meow=1");
        expect(start, &profile)?;
        send(start, &json!({ "type": "openGuestWindow" }))?;
        wait_for_windows(start, 2)?;
        close(start.devtools, "url", EMPTY)?;
        wait_for_windows(start, 1)?;

        let without_cookie = format!("{shows}#none");
        open_as_guest(start, &shows)?;
        expect(start, &without_cookie)?;
        // Chromium would crash.
        open_as_guest(start, "chrome://history")?;
        close(start.devtools, "url", EMPTY)?;
        open_as_guest(start, &sets)?;
        close(start.devtools, "url", &format!("{sets}#meow=1"))?;
        close(start.devtools, "url", &without_cookie)?;
        wait_for_windows(start, 1)?;
        open_as_guest(start, &shows)?;
        close(start.devtools, "url", &without_cookie)?;
        wait_for_windows(start, 1)?;
        close(start.devtools, "url", &profile)?;
        wait_for_end(meow)
    })?;
    if start.data.join("temporary").exists() {
        return Err(Error::Smoke("no data of a guest".to_owned()));
    }
    check_absent(start.data, &[VISITED], |_| true)
}

/// Another process hands the address over and ends.
fn open_as_guest(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let mut second = start.meow(&["--profile=temporary".to_owned(), address.to_owned()])?;
    wait_for_end(&mut second)
}
