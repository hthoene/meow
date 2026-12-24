//! The write-ahead log, which has the newest pages of a database that is in use.

use std::{collections::HashMap, ops::Range};

use super::cell::unsigned;

const HEADER_BYTES: usize = 32;
const FRAME_HEADER_BYTES: usize = 24;
/// The lowest bit tells in which order the checksums read their bytes.
const MAGIC: u64 = 0x377f_0682;

#[derive(Debug, Default)]
pub(super) struct Log {
    content: Vec<u8>,
    /// Where the last version of a page lies.
    pages: HashMap<u64, Range<usize>>,
}

impl Log {
    /// Uses everything up to the last complete change. What follows is unfinished, or left from before.
    pub(super) fn new(content: Vec<u8>, page_bytes: usize) -> Self {
        let mut log = Self::default();
        if log.find_pages(&content, page_bytes).is_some() {
            log.content = content;
        }
        log
    }

    pub(super) fn page(&self, number: u64) -> Option<&[u8]> {
        self.content.get(self.pages.get(&number)?.clone())
    }

    fn find_pages(&mut self, content: &[u8], page_bytes: usize) -> Option<()> {
        let magic = unsigned(content, 0, 4)?;
        let has_page_size = unsigned(content, 8, 4)? == u64::try_from(page_bytes).ok()?;
        if magic & !1 != MAGIC || !has_page_size {
            return None;
        }
        let is_big_endian = magic & 1 == 1;
        let salt = content.get(16..24)?;
        let mut sum = add((0, 0), content.get(..24)?, is_big_endian);
        if !is_sum(content.get(24..HEADER_BYTES)?, sum) {
            return None;
        }
        let mut changed = Vec::new();
        let mut start = HEADER_BYTES;
        while let Some(header) = content.get(start..start + FRAME_HEADER_BYTES) {
            let page = start + FRAME_HEADER_BYTES..start + FRAME_HEADER_BYTES + page_bytes;
            let Some(data) = content.get(page.clone()) else {
                break;
            };
            sum = add(sum, header.get(..8)?, is_big_endian);
            sum = add(sum, data, is_big_endian);
            if header.get(8..16)? != salt || !is_sum(header.get(16..)?, sum) {
                break;
            }
            start = page.end;
            changed.push((unsigned(header, 0, 4)?, page));
            // Only the last frame of a change says how many pages there are.
            if unsigned(header, 4, 4)? != 0 {
                self.pages.extend(changed.drain(..));
            }
        }
        Some(())
    }
}

/// Continues a checksum. All parts have a multiple of eight bytes.
fn add(sum: (u32, u32), bytes: &[u8], is_big_endian: bool) -> (u32, u32) {
    let read = if is_big_endian {
        u32::from_be_bytes
    } else {
        u32::from_le_bytes
    };
    let (numbers, _) = bytes.as_chunks::<4>();
    let (pairs, _) = numbers.as_chunks::<2>();
    pairs.iter().fold(sum, |(one, other), [first, second]| {
        let one = one.wrapping_add(read(*first)).wrapping_add(other);
        let other = other.wrapping_add(read(*second)).wrapping_add(one);
        (one, other)
    })
}

fn is_sum(stored: &[u8], (one, other): (u32, u32)) -> bool {
    stored == [one.to_be_bytes(), other.to_be_bytes()].concat()
}
