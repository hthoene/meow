//! Checks the colour behind a page that sets none while Meow is dark.

use super::{
    Start,
    screen::{self, SELECT_SCREEN},
    supervise,
};
use crate::error::Error;

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    screen::use_dark_mode(start)?;
    let page = format!("{address}/canvas");
    let meow = start.meow(&[SELECT_SCREEN.to_owned(), page.clone()])?;
    supervise(meow, |meow| {
        screen::watch(start, &page)?;
        super::close(start.devtools, "url", &page)?;
        super::wait_for_end(meow)
    })
}
