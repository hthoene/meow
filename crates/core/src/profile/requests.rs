//! Requests that Meow sends itself, beside those of the modules.

use meow_module_api::network::FetchId;

use super::Profile;
use crate::engine::Engine;

/// Modules count their requests from zero.
const FIRST: u64 = 1 << 63;

pub(super) fn is_own_request(id: FetchId) -> bool {
    id.raw() >= FIRST
}

impl<E: Engine> Profile<E> {
    pub(super) fn next_request(&mut self) -> FetchId {
        self.last_request += 1;
        FetchId::from_raw(FIRST + self.last_request)
    }
}
