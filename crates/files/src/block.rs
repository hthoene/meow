//! How an encrypted file is laid out: a header, and then blocks that are encrypted on their own.

use crate::key::FileId;

/// What programs see of a full block.
pub(crate) const BLOCK_BYTES: usize = 4096;
pub(crate) const NONCE_BYTES: usize = 12;
pub(crate) const TAG_BYTES: usize = 16;
/// What each block needs besides its content.
pub(crate) const EXTRA_BYTES: usize = NONCE_BYTES + TAG_BYTES;
pub(crate) const SEALED_BYTES: usize = BLOCK_BYTES + EXTRA_BYTES;

const MAGIC: [u8; 8] = *b"MEOWENC1";
pub const HEADER_BYTES: usize = MAGIC.len() + size_of::<FileId>();

const BLOCK: u64 = BLOCK_BYTES as u64;
const EXTRA: u64 = EXTRA_BYTES as u64;
const SEALED: u64 = SEALED_BYTES as u64;
const HEADER: u64 = HEADER_BYTES as u64;

/// What the first bytes of a file tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderStart {
    Empty,
    Encrypted(FileId),
    /// Not a file of a protected profile.
    Foreign,
}

/// Understands up to [`HEADER_BYTES`] from the start of a file. After a power loss, Windows can show zeros
/// instead of what was written last. Without its header, nothing in such a file can be read any more.
pub fn header_start(bytes: &[u8]) -> HeaderStart {
    if bytes.iter().all(|byte| *byte == 0) {
        return HeaderStart::Empty;
    }
    let id = bytes.strip_prefix(&MAGIC);
    let id = id.and_then(|rest| rest.first_chunk());
    id.map_or(HeaderStart::Foreign, |id| HeaderStart::Encrypted(*id))
}

pub(crate) fn header(id: &FileId) -> Vec<u8> {
    [MAGIC.as_slice(), id].concat()
}

/// The size that programs see of a file with this size on the disk.
pub fn visible_size(physical: u64) -> u64 {
    let blocks = physical.saturating_sub(HEADER);
    blocks / SEALED * BLOCK + (blocks % SEALED).saturating_sub(EXTRA)
}

/// The size on the disk of a file in which programs see that many bytes.
pub fn physical_size(visible: u64) -> u64 {
    let rest = visible % BLOCK;
    let rest = if rest > 0 { rest + EXTRA } else { 0 };
    HEADER + visible / BLOCK * SEALED + rest
}

/// Where a block lies on the disk.
pub(crate) fn block_offset(block: u64) -> u64 {
    HEADER + block * SEALED
}

/// The block with this byte, and where the byte lies in it.
pub(crate) fn locate(offset: u64) -> (u64, usize) {
    // The remainder of a small number is a small number.
    let within = usize::try_from(offset % BLOCK).unwrap_or_default();
    (offset / BLOCK, within)
}

pub(crate) fn block_start(block: u64) -> u64 {
    block * BLOCK
}

/// How many of `size` bytes the block has.
pub(crate) fn length_in(size: u64, block: u64) -> usize {
    let rest = size.saturating_sub(block_start(block)).min(BLOCK);
    usize::try_from(rest).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_lead_back_to_each_other() {
        for size in [0, 1, 4095, 4096, 4097, 8192, 1_000_000_007] {
            assert_eq!(visible_size(physical_size(size)), size);
        }
        // A new file, and one whose last block has no content yet.
        assert_eq!(visible_size(0), 0);
        assert_eq!(visible_size(physical_size(4096) + 5), 4096);
    }

    #[test]
    fn a_header_tells_whose_file_it_is() {
        let id = [7; 24];
        assert_eq!(header_start(&header(&id)), HeaderStart::Encrypted(id));
        assert_eq!(header_start(&[]), HeaderStart::Empty);
        assert_eq!(header_start(&[0; HEADER_BYTES]), HeaderStart::Empty);
        assert_eq!(header_start(b"SQLite format 3"), HeaderStart::Foreign);
        assert_eq!(header_start(&MAGIC), HeaderStart::Foreign);
    }
}
