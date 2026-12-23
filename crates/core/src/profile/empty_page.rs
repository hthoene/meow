//! What a tab shows before the user goes anywhere.

use super::Profile;
use crate::engine::Engine;

pub(crate) const EMPTY_PAGE: &str = "about:blank";
/// The empty page of private windows tells what they are.
pub(crate) const PRIVATE_PAGE: &str = "meow://private/";

impl<E: Engine> Profile<E> {
    pub(super) fn empty_page(&self) -> &'static str {
        if self.is_temporary() {
            PRIVATE_PAGE
        } else {
            EMPTY_PAGE
        }
    }

    pub(super) fn is_empty_page(&self, address: &str) -> bool {
        address == EMPTY_PAGE || address == self.empty_page()
    }
}
