//! Checks the colour behind a page that sets none while Meow is dark.

use super::{
    Start,
    screen::{self, SELECT_SCREEN, WHITE},
    supervise, wait,
};
use crate::error::Error;

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    screen::use_dark_mode(start)?;
    let page = format!("{address}/canvas");
    let meow = start.meow(&[SELECT_SCREEN.to_owned(), page.clone()])?;
    supervise(meow, |meow| {
        wait("a page without colours in white", || {
            // Not in the middle, because the mouse pointer is there and belongs to the picture.
            let colors = screen::colors(start, &page, "[[innerWidth / 4, innerHeight / 4]]")?;
            (colors == [WHITE]).then_some(())
        })?;
        super::close(start.devtools, "url", &page)?;
        super::wait_for_end(meow)
    })
}
