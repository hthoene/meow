//! Updates from publishing to the first start, with real files and processes but without a network.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a failed step fails the test"
)]

mod downloads;
mod launcher;
mod publisher;
