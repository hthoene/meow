//! Decrypts more than asked for while someone reads a large file from start to end.
//!
//! SQLite reads single pages. It would normally map a large database into its memory instead, which
//! cannot work with encrypted files.

use crate::block::{BLOCK_BYTES, block_start, locate};

/// Reading further begins after that many blocks in a row.
const MIN_RUN: u64 = 8;
pub(crate) const AHEAD_BLOCKS: u64 = 64;

#[derive(Default)]
pub(crate) struct ReadAhead {
    /// The block after the ones that were read last.
    next: u64,
    /// How many blocks were read in a row.
    run: u64,
    /// The decrypted blocks before `next`.
    text: Vec<u8>,
}

impl ReadAhead {
    /// Returns whether everything was there.
    pub(crate) fn copy(&self, output: &mut [u8], offset: u64) -> bool {
        let length = u64::try_from(self.text.len()).unwrap_or(u64::MAX);
        let start = block_start(self.next).saturating_sub(length);
        let from = offset.checked_sub(start).map(usize::try_from);
        let Some(Ok(from)) = from else { return false };
        let text = self.text.get(from..).and_then(|text| {
            let text = text.get(..output.len())?;
            Some(text)
        });
        text.inspect(|text| output.copy_from_slice(text)).is_some()
    }

    /// Tells whether it is worth reading [`AHEAD_BLOCKS`] from `first`, instead of up to `last`.
    pub(crate) fn follow(&mut self, first: u64, last: u64) -> bool {
        self.text.clear();
        self.run = if first == self.next {
            self.run + (last - first + 1)
        } else {
            0
        };
        self.next = last + 1;
        self.run >= MIN_RUN && last - first < AHEAD_BLOCKS
    }

    /// Remembers full blocks that were read ahead.
    pub(crate) fn keep(&mut self, first: u64, text: &[u8]) {
        let end = text.len() - text.len() % BLOCK_BYTES;
        let text = text.get(..end).unwrap_or_default();
        self.text.extend_from_slice(text);
        self.next = first + locate(u64::try_from(end).unwrap_or_default()).0;
    }

    /// Something changed.
    pub(crate) fn forget(&mut self) {
        *self = Self::default();
    }
}
