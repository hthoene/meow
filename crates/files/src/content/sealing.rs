//! Encrypts and decrypts one block.

use std::{cell::RefCell, io};

use crate::{
    block::{EXTRA_BYTES, NONCE_BYTES},
    key::{FileKey, broken, fill_random},
};

impl FileKey {
    pub(super) fn seal_block(
        &self,
        block: u64,
        text: &[u8],
        output: &mut Vec<u8>,
    ) -> io::Result<()> {
        let nonce = random_nonce()?;
        output.extend_from_slice(&nonce);
        let start = output.len();
        output.extend_from_slice(text);
        let text = output.get_mut(start..).unwrap_or_default();
        let tag = self.seal(nonce, block, text)?;
        output.extend_from_slice(&tag);
        Ok(())
    }

    /// Leaves the content where it was, behind the nonce.
    pub(super) fn open_block<'a>(&self, block: u64, sealed: &'a mut [u8]) -> io::Result<&'a [u8]> {
        if sealed.iter().all(|byte| *byte == 0) {
            let end = sealed.len().checked_sub(EXTRA_BYTES).ok_or_else(broken)?;
            return sealed.get(..end).ok_or_else(broken);
        }
        let (nonce, sealed) = sealed.split_first_chunk_mut().ok_or_else(broken)?;
        self.open(*nonce, block, sealed)
    }
}

/// Asks the system for many at once, which is faster.
fn random_nonce() -> io::Result<[u8; NONCE_BYTES]> {
    const COUNT: usize = 256;
    thread_local! {
        static WAITING: RefCell<Vec<[u8; NONCE_BYTES]>> = const { RefCell::new(Vec::new()) };
    }
    WAITING.with_borrow_mut(|waiting| {
        if waiting.is_empty() {
            let mut bytes = [0; COUNT * NONCE_BYTES];
            fill_random(&mut bytes)?;
            waiting.extend(bytes.as_chunks().0);
        }
        waiting.pop().ok_or_else(broken)
    })
}
