//! Opens the page with the extensions and the settings in turn. Then Chromium itself brings a hidden tab to the
//! front, which Meow has to follow, or the settings would stay behind that tab.

use serde_json::json;

use super::{Start, page::evaluate, profiles::send, supervise, targets, wait, wait_for_end};
use crate::error::Error;

const EXTENSIONS: &str = "chrome://extensions/";
const SETTINGS: &str = "meow://settings/";
/// One of the few pages that may do this.
const BOOKMARKS: &str = "chrome://bookmarks/";
const COME_TO_FRONT: &str = "chrome.windows.getCurrent()
    .then(({ id }) => chrome.windows.update(id, { focused: true }))
    .then(() => true)";
const IS_VISIBLE: &str = "document.visibilityState === 'visible'";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let extensions = json!({ "type": "chooseMainMenuEntry", "entry": "extensions" });
    let settings = json!({ "type": "openSettings" });
    let meow = start.meow(&[address.to_owned(), BOOKMARKS.to_owned()])?;
    supervise(meow, |meow| {
        expect_only(start, BOOKMARKS)?;
        for _ in 0..2 {
            send(start, &extensions)?;
            expect_only(start, EXTENSIONS)?;
            send(start, &settings)?;
            expect_only(start, SETTINGS)?;
        }
        wait("a tab that Chromium brings to the front", || {
            let targets = targets(start.devtools);
            let page = targets.iter().find(|target| target["url"] == BOOKMARKS)?;
            evaluate(start.devtools, page, COME_TO_FRONT)
        })?;
        expect_only(start, BOOKMARKS)?;
        send(start, &settings)?;
        expect_only(start, SETTINGS)?;
        send(start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}

/// Waits until this is the only visible one of the pages, and open only once.
fn expect_only(start: &Start<'_>, address: &str) -> Result<(), Error> {
    wait(&format!("only {address} in front"), || {
        let targets = targets(start.devtools);
        let pages = [EXTENSIONS, SETTINGS, BOOKMARKS];
        let open = targets
            .iter()
            .filter(|target| pages.iter().any(|page| target["url"] == *page));
        let visible: Option<Vec<_>> = open
            .map(|page| Some((page, evaluate(start.devtools, page, IS_VISIBLE)? == true)))
            .collect();
        let visible = visible?;
        let own = visible.iter().filter(|(page, _)| page["url"] == *address);
        let mut in_front = visible.iter().filter(|(_, is_visible)| *is_visible);
        let is_alone = in_front.next()?.0["url"] == *address && in_front.next().is_none();
        (is_alone && own.count() == 1).then_some(())
    })
}
