//! Checks that what floats above a page really covers it: the suggestions of the address bar and the image of
//! a dragged tab. Their windows never get the focus, which would bring them to the front.

use serde_json::{Value, json};

use super::{
    Start, close,
    page::evaluate,
    profiles::{send, target},
    screen::{self, SELECT_SCREEN, WHITE},
    supervise, wait, wait_for_end,
};
use crate::error::Error;

const SUGGESTIONS: &str = "meow://ui/suggestions.html";
const DRAG_IMAGE: &str = "meow://ui/drag-image.html";
/// Where the window is on the screen.
const PLACE: &str = "[screenX, screenY, innerWidth, innerHeight]";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    screen::use_dark_mode(start)?;
    let [other, page] = ["other", "above-page"].map(|name| format!("{address}/{name}"));
    let meow = start.meow(&[SELECT_SCREEN.to_owned(), other.clone(), page.clone()])?;
    supervise(meow, |meow| {
        wait("the first page", || target(start, &other))?;
        // The window of the second page comes to the front after the one with the list is there.
        send_to(start, "suggestions", &json!({ "type": "prepare" }))?;
        wait("the page with the list", || target(start, SUGGESTIONS))?;
        send(start, &json!({ "type": "activateTab", "id": 2 }))?;
        screen::watch(start, &page)?;

        // An address bar in the middle of the page.
        let place = json!({ "x": 100, "y": 200, "width": 300, "height": 30 });
        let find =
            json!({ "type": "find", "tab": 2, "number": 1, "text": "127.0.0.1", "place": place });
        send_to(start, "suggestions", &find)?;
        expect_above(start, &page, SUGGESTIONS)?;
        send_to(start, "suggestions", &json!({ "type": "hide" }))?;

        let pointer = json!({ "x": 100, "y": 300 });
        let drag =
            json!({ "type": "drag", "id": 2, "pointer": pointer, "width": 200, "height": 40 });
        send_to(start, "transfer", &drag)?;
        expect_above(start, &page, DRAG_IMAGE)?;
        send_to(start, "transfer", &json!({ "type": "cancel" }))?;

        for page in [&other, &page] {
            close(start.devtools, "url", page)?;
        }
        wait_for_end(meow)
    })
}

fn send_to(start: &Start<'_>, part: &str, command: &Value) -> Result<(), Error> {
    send(start, &json!({ "type": part, "command": command }))
}

/// The window has to be visible from its top to its bottom, and the page right below it.
fn expect_above(start: &Start<'_>, page: &str, window: &str) -> Result<(), Error> {
    wait(&format!("{window} above the page"), || {
        let place = evaluate(start.devtools, &target(start, window)?, PLACE)?;
        let [left, top, width, height] = serde_json::from_value::<[Value; 4]>(place).ok()?;
        // No text reaches the right edge.
        let points = format!(
            "[8, {height} - 8, {height} + 8]
                .map((y) => [{left} + {width} - 8 - screenX, {top} + y - screenY])"
        );
        let colors = screen::colors(start, page, &points)?;
        eprintln!("COLORS {window} {colors:?}");
        let is_page: Vec<_> = colors.iter().map(|color| color == WHITE).collect();
        (is_page == [false, false, true]).then_some(())
    })
}
