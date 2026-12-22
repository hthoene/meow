//! Public lists of rules or websites, for the modules that work with them.
//!
//! Such lists are downloaded while Meow runs and are not part of it, because their licenses differ from
//! Meow's. Every list is kept until a newer one has arrived completely, so a failed download, a login page
//! of a hotel or no connection at all never weaken a protection.

mod check;
mod sites;
mod store;
mod updates;

pub use check::{Rejection, check_entries, check_pinned, check_text, hex_digest};
pub use sites::{Sites, site_of, with_parents};
pub use store::{Record, content, forget_unknown, record};
pub use updates::{Accepted, ListFile, Scope, Updates, now};
