//! The last block of a file. It is written again each time the file grows, so a power loss or a full disk
//! can leave it unreadable.

use std::io;

use tracing::warn;

use super::{Content, RawFile, check_empty, memory::End};
use crate::block::{
    SEALED_BYTES, block_offset, block_start, length_in, locate, physical_size, visible_size,
};

impl Content {
    pub(super) fn visible_size(&self, file: &impl RawFile) -> io::Result<u64> {
        let physical = file.size()?;
        if self.key.get().is_none() {
            return check_empty(file).map(|()| 0);
        }
        match self.check_end(file, physical)? {
            End::Torn {
                block,
                physical: torn,
            } if torn == physical => Ok(block_start(block)),
            _ => Ok(visible_size(physical)),
        }
    }

    /// Looks at the last block once.
    fn check_end(&self, file: &impl RawFile, physical: u64) -> io::Result<End> {
        let mut memory = self.memory();
        let visible = visible_size(physical);
        if !matches!(memory.end, End::Unknown) || visible == 0 {
            return Ok(memory.end);
        }
        let (block, _) = locate(visible - 1);
        let mut sealed = vec![0; SEALED_BYTES];
        let length = file.read_at(&mut sealed, block_offset(block))?;
        sealed.truncate(length);
        let text = self.key()?.open_block(block, &mut sealed);
        let end = match text {
            Ok(text) => {
                if !memory.is_shared {
                    memory.last = Some((block, text.to_owned()));
                }
                End::Sound
            }
            Err(_) => End::Torn { block, physical },
        };
        // Another process may only have been in the middle of a change.
        if !memory.is_shared || matches!(end, End::Sound) {
            memory.end = end;
        }
        Ok(end)
    }

    /// Returns the size, after a torn end was cut off.
    pub(super) fn begin_change(&self, file: &impl RawFile) -> io::Result<u64> {
        let physical = file.size()?;
        let end = self.check_end(file, physical)?;
        let mut memory = self.memory();
        memory.end = End::Sound;
        memory.ahead.forget();
        match end {
            End::Torn {
                block,
                physical: torn,
            } if torn == physical => {
                file.set_size(block_offset(block))?;
                Ok(block_start(block))
            }
            _ => Ok(visible_size(physical)),
        }
    }

    /// The disk may be full. A block that was about to get longer is torn then, although a part of it
    /// had been there before. `sealed` begins with what should have become of this block, and `size` is
    /// the one from before.
    pub(super) fn restore_end(
        &self,
        file: &impl RawFile,
        sealed: &mut [u8],
        block: u64,
        size: u64,
    ) {
        let mut restore = || {
            let end = sealed.len().min(SEALED_BYTES);
            let sealed = sealed.get_mut(..end).unwrap_or_default();
            let text = self.key()?.open_block(block, sealed)?;
            let before = text.get(..length_in(size, block)).unwrap_or_default();
            if !before.is_empty() {
                let mut sealed = Vec::with_capacity(SEALED_BYTES);
                self.key()?.seal_block(block, before, &mut sealed)?;
                file.write_at(&sealed, block_offset(block))?;
            }
            file.set_size(physical_size(size))
        };
        let restored: io::Result<()> = restore();
        if let Err(cause) = restored {
            warn!(kind = ?cause.kind(), "the end of a file is lost");
        }
        self.memory().end = End::Unknown;
    }
}
