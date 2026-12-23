//! What is known about an open file without the disk.

use crate::{block::locate, read_ahead::ReadAhead};

#[derive(Default)]
pub(super) struct Memory {
    /// The last block with its content. Logs grow in small steps.
    pub(super) last: Option<(u64, Vec<u8>)>,
    pub(super) ahead: ReadAhead,
    pub(super) end: End,
    /// Another process can change the file as well.
    pub(super) is_shared: bool,
}

/// A power loss can tear the last block, because it is written again each time the file grows.
#[derive(Default, Clone, Copy)]
pub(super) enum End {
    #[default]
    Unknown,
    Sound,
    /// The file ends before this block, as long as it has this size on the disk.
    Torn {
        block: u64,
        physical: u64,
    },
}

impl Memory {
    pub(super) fn forget(&mut self) {
        self.last = None;
        self.end = End::Unknown;
        self.ahead.forget();
    }

    pub(super) fn replace_last(&mut self, last: Option<(u64, Vec<u8>)>) {
        self.last = last.filter(|_| !self.is_shared);
    }

    /// Reads without the disk if possible.
    pub(super) fn copy(&self, output: &mut [u8], offset: u64) -> Option<usize> {
        if let Some((block, text)) = &self.last {
            let (wanted, skipped) = locate(offset);
            if wanted == *block {
                let text = text.get(skipped..).unwrap_or_default();
                let length = text.len().min(output.len());
                let (output, _) = output.split_at_mut_checked(length)?;
                output.copy_from_slice(text.get(..length)?);
                return Some(length);
            }
        }
        self.ahead.copy(output, offset).then_some(output.len())
    }
}
