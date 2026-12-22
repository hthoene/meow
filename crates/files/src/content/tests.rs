use std::cell::RefCell;

use super::*;

#[derive(Default)]
struct Bytes(RefCell<Vec<u8>>);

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
        let end = start + content.len();
        if bytes.len() < end {
            bytes.resize(end, 0);
        }
        bytes[start..end].copy_from_slice(content);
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
fn what_is_damaged_or_foreign_is_an_error() {
    let (profile, other) = (ProfileKey::random().unwrap(), ProfileKey::random().unwrap());
    let file = Bytes::default();
    open(&profile, &file).write(&file, &[7; 10_000], 0).unwrap();
    let mut text = [0; 10];
    let with_other = open(&other, &file);
    assert!(with_other.read(&file, &mut text, 0).is_err());

    // Also a block that belongs somewhere else.
    file.0.borrow_mut().copy_within(32..32 + 4124, 32 + 4124);
    let content = open(&profile, &file);
    assert_eq!(content.read(&file, &mut text, 0).unwrap(), 10);
    assert!(content.read(&file, &mut text, 4096).is_err());

    let readable = Bytes(b"SQLite format 3 and more than a header".to_vec().into());
    assert!(
        Content::default()
            .prepare(&profile, &readable, true)
            .is_err()
    );
}

#[test]
fn a_shared_file_is_always_read_from_the_disk() {
    let profile = ProfileKey::random().unwrap();
    let file = Bytes::default();
    let ours = open(&profile, &file);
    ours.write(&file, b"before", 0).unwrap();
    ours.share();
    open(&profile, &file).write(&file, b"behind", 0).unwrap();
    assert_eq!(read_all(&ours, &file), b"behind");
}
