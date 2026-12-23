//! Blocks that cannot be decrypted.

use std::{io, sync::atomic::Ordering::Relaxed, thread, time::Duration};

use tracing::warn;

use super::{Content, RawFile};
use crate::{
    block::{BLOCK_BYTES, SEALED_BYTES, block_offset},
    key::FileKey,
};

/// Another process may be in the middle of writing a block.
const ATTEMPTS: usize = 5;
const PAUSE: Duration = Duration::from_millis(1);

impl Content {
    /// Returns zeros if the block stays unreadable. Chromium knows how to go on with a database whose
    /// content is wrong, like after a power loss. If the disk seems to fail instead, it never writes
    /// again, and a website could not store anything any more.
    pub(super) fn open_damaged(
        &self,
        key: &FileKey,
        file: &impl RawFile,
        block: u64,
    ) -> io::Result<[u8; BLOCK_BYTES]> {
        let mut text = [0; BLOCK_BYTES];
        let attempts = if self.memory().is_shared { ATTEMPTS } else { 0 };
        for _ in 0..attempts {
            thread::sleep(PAUSE);
            let mut sealed = [0; SEALED_BYTES];
            file.read_at(&mut sealed, block_offset(block))?;
            if let Ok(found) = key.open_block(block, &mut sealed) {
                for (target, byte) in text.iter_mut().zip(found) {
                    *target = *byte;
                }
                return Ok(text);
            }
        }
        if !self.is_damaged.swap(true, Relaxed) {
            warn!("a file of a profile is damaged");
        }
        Ok(text)
    }
}
