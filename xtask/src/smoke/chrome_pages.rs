//! Opens Chromium's page with the extensions and the settings in turn. Chromium's own command for the first one
//! would bring its tab to the front without Meow, and the settings would stay behind it.

use serde_json::{Value, json};

use super::{
    Start,
    page::evaluate,
    profiles::{INTERFACE, send, target},
    supervise, targets, wait, wait_for_end,
};
use crate::error::Error;

const EXTENSIONS: &str = "chrome://extensions/";
const SETTINGS: &str = "meow://settings/";
const ADDRESS: &str = "document.getElementById('address').value";
const IS_VISIBLE: &str = "document.visibilityState === 'visible'";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let extensions = json!({ "type": "chooseMainMenuEntry", "entry": "extensions" });
    let settings = json!({ "type": "openSettings" });
    let meow = start.meow(&[address.to_owned()])?;
    supervise(meow, |meow| {
        for _ in 0..2 {
            send(start, &extensions)?;
            expect_in_front(start, EXTENSIONS)?;
            send(start, &settings)?;
            expect_in_front(start, SETTINGS)?;
        }
        send(start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}

/// Waits until this one of the two pages is the only visible one and open only once, and Meow knows that.
fn expect_in_front(start: &Start<'_>, address: &str) -> Result<(), Error> {
    wait(&format!("only {address} in front"), || {
        let targets = targets(start.devtools);
        let is_page = |target: &&Value| target["url"] == EXTENSIONS || target["url"] == SETTINGS;
        let mut own = 0;
        for page in targets.iter().filter(is_page) {
            let is_own = page["url"] == *address;
            own += usize::from(is_own);
            if (evaluate(start.devtools, page, IS_VISIBLE)? == true) != is_own {
                return None;
            }
        }
        let shown = evaluate(start.devtools, &target(start, INTERFACE)?, ADDRESS)?;
        let is_known = shown.as_str()?.trim_end_matches('/') == address.trim_end_matches('/');
        (own == 1 && is_known).then_some(())
    })
}
