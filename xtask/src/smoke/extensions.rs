//! Checks an extension with a background worker and a content script, hidden tabs and an extension from
//! another program. The profiles come next, because they have to share none of it.

use std::process::Child;

use serde_json::Value;

use super::{Start, close, external, profiles, supervise, targets, wait, wait_for_end};
use crate::error::Error;

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let extension = start.root.join("xtask/fixtures/extension");
    let _entry = external::Entry::create(start.root, start.data)?;
    let meow = start.meow(&[
        format!("--load-extension={}", extension.display()),
        format!("{address}/first"),
        format!("{address}/start"),
    ])?;
    supervise(meow, |meow| drive(meow, start.devtools))?;
    profiles::check(start, address)
}

fn drive(meow: &mut Child, devtools: u16) -> Result<(), Error> {
    let expected = [
        ("the interface", "url", "meow://ui/index.html"),
        // Only one of the two is ever shown, and the tab of the extension then covers that one.
        ("the first page", "title", "content script /first hidden"),
        ("the page", "title", "content script /start hidden"),
        (
            "the tab of the extension",
            "title",
            "content script /from-extension visible",
        ),
    ];
    wait(
        "the interface, two hidden pages and the visible tab of the extension",
        || {
            let targets = targets(devtools);
            let found = |(_, key, value): &(_, &str, &str)| {
                let is_match = |target: &&Value| target[*key] == *value;
                targets.iter().filter(is_match).count() == 1
            };
            expected.iter().all(found).then_some(())
        },
    )?;
    external::check(devtools)?;
    for (_, key, title) in &expected[1..] {
        close(devtools, key, title)?;
    }
    wait_for_end(meow)
}
