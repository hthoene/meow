use std::cell::{Cell, RefCell};

use super::*;

/// A file on a disk that has only a certain number of bytes, or endless ones.
#[derive(Default)]
struct Bytes(RefCell<Vec<u8>>, Cell<Option<usize>>);

impl RawFile for Bytes {
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
        let bytes = self.0.borrow();
        let start = usize::try_from(offset).unwrap().min(bytes.len());
        let length = buffer.len().min(bytes.len() - start);
        buffer[..length].copy_from_slice(&bytes[start..start + length]);
        Ok(length)
    }

    fn write_at(&self, content: &[u8], offset: u64) -> io::Result<()> {
        let mut bytes = self.0.borrow_mut();
        let start = usize::try_from(offset).unwrap();
        let wanted = start + content.len();
        let end = self.1.get().map_or(wanted, |size| wanted.min(size));
        let end = end.max(start);
        if bytes.len() < end {
            bytes.resize(end, 0);
        }
        bytes[start..end].copy_from_slice(&content[..end - start]);
        if end < wanted {
            return Err(io::ErrorKind::StorageFull.into());
        }
        Ok(())
    }

    fn size(&self) -> io::Result<u64> {
        Ok(self.0.borrow().len() as u64)
    }

    fn set_size(&self, size: u64) -> io::Result<()> {
        let size = usize::try_from(size).unwrap();
        self.0.borrow_mut().resize(size, 0);
        Ok(())
    }
}

/// Repeatable numbers below a limit.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit as u64).unwrap()
    }

    fn bytes(&mut self, length: usize) -> Vec<u8> {
        (0..length).map(|_| self.0.to_le_bytes()[0]).collect()
    }
}

fn open(profile: &ProfileKey, file: &Bytes) -> Content {
    let content = Content::default();
    content.prepare(profile, file, true).unwrap();
    content
}

fn read_all(content: &Content, file: &Bytes) -> Vec<u8> {
    let mut text = vec![0; usize::try_from(content.size(file).unwrap()).unwrap() + 9];
    let length = content.read(file, &mut text, 0).unwrap();
    text.truncate(length);
    text
}

#[test]
fn behaves_like_a_normal_file() {
    let profile = ProfileKey::random().unwrap();
    let mut numbers = Numbers(1);
    for _ in 0..40 {
        let (file, mut expected) = (Bytes::default(), Vec::<u8>::new());
        let content = open(&profile, &file);
        for _ in 0..60 {
            let (offset, length) = (numbers.below(150_000), numbers.below(15_000));
            match numbers.below(6) {
                0 | 1 => {
                    let bytes = numbers.bytes(length);
                    content.write(&file, &bytes, offset as u64).unwrap();
                    if !bytes.is_empty() {
                        let end = offset + length;
                        expected.resize(expected.len().max(end), 0);
                        expected[offset..end].copy_from_slice(&bytes);
                    }
                }
                2 => {
                    content.resize(&file, offset as u64).unwrap();
                    expected.resize(offset, 0);
                }
                3 => {
                    let bytes = numbers.bytes(length % 300);
                    assert_eq!(
                        content.append(&file, &bytes).unwrap(),
                        expected.len() as u64
                    );
                    expected.extend(bytes);
                }
                // One page after the other, which is read ahead.
                4 => {
                    for (index, page) in expected.chunks(4096).enumerate() {
                        let mut read = vec![1; page.len()];
                        let length = content.read(&file, &mut read, index as u64 * 4096).unwrap();
                        assert_eq!((length, &*read), (page.len(), page));
                    }
                }
                _ => {
                    let mut read = vec![0; length];
                    let read_length = content.read(&file, &mut read, offset as u64).unwrap();
                    let start = offset.min(expected.len());
                    let end = (offset + length).min(expected.len()).max(start);
                    assert_eq!(read[..read_length], expected[start..end]);
                }
            }
            assert_eq!(content.size(&file).unwrap(), expected.len() as u64);
        }
        assert_eq!(read_all(&open(&profile, &file), &file), expected);
    }
}

#[test]
fn a_torn_last_block_is_cut_off() {
    let profile = ProfileKey::random().unwrap();
    let file = Bytes::default();
    open(&profile, &file).write(&file, &[7; 10_000], 0).unwrap();
    *file.0.borrow_mut().last_mut().unwrap() ^= 1;

    let content = Content::default();
    content.prepare(&profile, &file, false).unwrap();
    assert_eq!(content.size(&file).unwrap(), 8192);
    assert_eq!(read_all(&content, &file), [7; 8192]);
    content.append(&file, b"new").unwrap();
    let expected = [[7; 8192].as_slice(), b"new"].concat();
    assert_eq!(read_all(&open(&profile, &file), &file), expected);
}

#[test]
fn damaged_blocks_become_zeros_and_can_be_written_again() {
    let (profile, other) = (ProfileKey::random().unwrap(), ProfileKey::random().unwrap());
    let file = Bytes::default();
    open(&profile, &file).write(&file, &[7; 10_000], 0).unwrap();
    let with_other = open(&other, &file);
    assert_eq!(read_all(&with_other, &file), [0; 8192]);

    // Also a block that belongs somewhere else.
    file.0.borrow_mut().copy_within(32..32 + 4124, 32 + 4124);
    let content = open(&profile, &file);
    let mut expected = [7; 10_000];
    expected[4096..8192].fill(0);
    assert_eq!(read_all(&content, &file), expected);
    content.write(&file, &[8; 10], 5000).unwrap();
    expected[5000..5010].fill(8);
    assert_eq!(read_all(&open(&profile, &file), &file), expected);
}

#[test]
fn a_readable_file_is_an_error() {
    let profile = ProfileKey::random().unwrap();
    let content = b"SQLite format 3 and more than a header".to_vec();
    let readable = Bytes(content.into(), Cell::default());
    let prepared = Content::default().prepare(&profile, &readable, true);
    assert!(prepared.is_err());
}

#[test]
fn a_shared_file_is_always_read_from_the_disk() {
    let profile = ProfileKey::random().unwrap();
    let file = Bytes::default();
    let ours = open(&profile, &file);
    ours.write(&file, b"before", 0).unwrap();
    ours.share();
    let id = ours.id().unwrap();
    let key = FileKey::new(&profile.for_file(id).unwrap()).unwrap();
    let theirs = Content::received(*id, key);
    theirs.write(&file, b"behind", 0).unwrap();
    assert_eq!(read_all(&ours, &file), b"behind");
    ours.write(&file, b"beyond", 0).unwrap();
    assert_eq!(read_all(&theirs, &file), b"beyond");
}

#[test]
fn a_full_disk_takes_nothing_away() {
    let profile = ProfileKey::random().unwrap();
    for size in [1, 1000, 4095, 4096, 5000] {
        let file = Bytes::default();
        let content = open(&profile, &file);
        let expected = vec![7; size];
        content.write(&file, &expected, 0).unwrap();
        // Room for a part of the block.
        file.1.set(Some(file.0.borrow().len() + 20));
        assert!(content.append(&file, &[8; 5000]).is_err());
        assert_eq!(read_all(&content, &file), expected, "{size}");
        assert_eq!(read_all(&open(&profile, &file), &file), expected, "{size}");
        assert!(content.write(&file, &[8; 5000], 20_000).is_err());
        assert_eq!(read_all(&open(&profile, &file), &file), expected);

        file.1.set(None);
        content.append(&file, b"more").unwrap();
        let expected = [&expected, b"more".as_slice()].concat();
        assert_eq!(read_all(&open(&profile, &file), &file), expected);
    }
}

/// Windows leaves zeros after a power loss if it knew the size of a file, but not its content yet.
#[test]
fn a_file_of_zeros_is_empty() {
    let profile = ProfileKey::random().unwrap();
    let file = Bytes(vec![0; 9000].into(), Cell::default());
    let content = Content::default();
    content.prepare(&profile, &file, false).unwrap();
    assert!(read_all(&content, &file).is_empty());
    open(&profile, &file).append(&file, b"new").unwrap();
    assert_eq!(read_all(&open(&profile, &file), &file), b"new");
}

#[test]
fn a_damaged_file_can_be_emptied() {
    let profile = ProfileKey::random().unwrap();
    let file = Bytes(vec![9; 9000].into(), Cell::default());
    let content = Content::default();
    content.prepare_emptied(&profile, &file).unwrap();
    assert!(read_all(&content, &file).is_empty());
    content.write(&file, b"new", 0).unwrap();
    assert_eq!(read_all(&open(&profile, &file), &file), b"new");
}

/// The other process was in the middle of a change when this one looked.
#[test]
fn the_end_of_a_shared_file_is_looked_at_again() {
    let profile = ProfileKey::random().unwrap();
    let file = Bytes::default();
    let ours = open(&profile, &file);
    ours.write(&file, &[7; 5000], 0).unwrap();
    let ours = open(&profile, &file);
    ours.share();
    *file.0.borrow_mut().last_mut().unwrap() ^= 1;
    assert_eq!(ours.size(&file).unwrap(), 4096);
    *file.0.borrow_mut().last_mut().unwrap() ^= 1;
    assert_eq!(ours.size(&file).unwrap(), 5000);
}
