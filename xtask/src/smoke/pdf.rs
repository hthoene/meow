//! Opens a PDF and looks at the buttons above it. An update of Chromium can bring new ones that need an
//! account at Google, and Meow has to switch those off. It can also lose the one for writing text, which
//! only Meow switches on.

use serde_json::json;

use super::{
    Start, inspected::starting_with, page::evaluate, profiles::send, supervise, wait, wait_for_end,
};
use crate::{error::Error, files};

const FILE: &str = "timetable.pdf";
/// Chromium repairs the missing table of contents.
const CONTENT: &str = "%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 400 300]>>endobj
trailer<</Root 1 0 R>>
%%EOF";
const VIEWER: &str = "chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai/";
/// The names of all buttons that Meow does not know. Fails while the ones for drawing and writing are
/// missing, because the optional ones appear together with them.
const UNKNOWN: &str = "(() => {
    const known = ['sidenavToggle', 'fit', 'rotate', 'annotate', 'text-annotate', 'undo', 'redo',
        'downloads', 'print', 'more', 'twoPageViewButton', 'presentButton', 'show-annotations-button',
        'properties-button'];
    const bar = document.querySelector('pdf-viewer').shadowRoot.querySelector('#toolbar').shadowRoot;
    const has = (id) => bar.querySelector(id) !== null;
    if (!has('#annotate') || !has('#text-annotate')) throw new Error();
    const buttons = [...bar.querySelectorAll('#toolbar [id], #menu [id]')]
        .filter(({ localName }) => localName === 'button' || localName.includes('-'));
    return buttons.map(({ id }) => id).filter((id) => !known.includes(id)).join(', ');
})()";

pub(super) fn check(start: &Start<'_>, _address: &str) -> Result<(), Error> {
    let file = start.data.join(FILE);
    files::write(&file, CONTENT)?;
    let meow = start.meow(&[file.display().to_string()])?;
    supervise(meow, |meow| {
        let unknown = wait("the buttons above a PDF", || {
            let unknown = evaluate(start.devtools, &starting_with(start, VIEWER)?, UNKNOWN)?;
            unknown.as_str().map(str::to_owned)
        })?;
        if !unknown.is_empty() {
            return Err(Error::Smoke(format!(
                "only known buttons above a PDF, but got {unknown}"
            )));
        }
        send(start, &json!({ "type": "closeWindow" }))?;
        wait_for_end(meow)
    })
}
