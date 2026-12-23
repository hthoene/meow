//! Opens a private window beside a profile, ends it and opens another one. Cookies tell whether it gets or
//! leaves something. At last, nothing about the visited pages may be on the disk.

use serde_json::json;

use super::{
    SET_COOKIE, SHOW_COOKIE, Start, close,
    profiles::{EMPTY, check_absent, expect, send, wait_for_windows},
    supervise, wait_for_end,
};
use crate::error::Error;

const FIRST_PAGE: &str = "meow://private/";
/// Part of every address that only private windows visit.
const VISITED: &str = "?privately-visited";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let profile = format!("{address}{SET_COOKIE}");
    let shows = format!("{address}{SHOW_COOKIE}{VISITED}");
    let sets = format!("{address}{SET_COOKIE}{VISITED}");
    let meow = start.meow(&["--profile=1".to_owned(), profile.clone()])?;
    supervise(meow, |meow| {
        let profile = format!("{profile}#meow=1");
        expect(start, &profile)?;
        send(start, &json!({ "type": "openPrivateWindow" }))?;
        wait_for_windows(start, 2)?;
        close(start.devtools, "url", FIRST_PAGE)?;
        wait_for_windows(start, 1)?;

        let without_cookie = format!("{shows}#none");
        open_privately(start, &shows)?;
        expect(start, &without_cookie)?;
        // Chromium would crash.
        open_privately(start, "chrome://history")?;
        close(start.devtools, "url", EMPTY)?;
        open_privately(start, &sets)?;
        close(start.devtools, "url", &format!("{sets}#meow=1"))?;
        close(start.devtools, "url", &without_cookie)?;
        wait_for_windows(start, 1)?;
        open_privately(start, &shows)?;
        close(start.devtools, "url", &without_cookie)?;
        wait_for_windows(start, 1)?;
        close(start.devtools, "url", &profile)?;
        wait_for_end(meow)
    })?;
    if start.data.join("temporary").exists() {
        return Err(Error::Smoke("no data of private windows".to_owned()));
    }
    check_absent(start.data, &[VISITED], |_| true)
}

/// Another process hands the address over and ends.
fn open_privately(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let mut second = start.meow(&["--profile=temporary".to_owned(), address.to_owned()])?;
    wait_for_end(&mut second)
}
