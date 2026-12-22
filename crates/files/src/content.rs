//! Reads and writes an encrypted file as if it were a normal one.

mod memory;
mod sealing;

use std::{
    cell::RefCell,
    io,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError, RwLock},
};

use self::memory::{End, Memory};
use crate::{
    block::{
        BLOCK_BYTES, EXTRA_BYTES, HEADER_BYTES, HeaderStart, NONCE_BYTES, SEALED_BYTES,
        block_offset, block_start, header, header_start, length_in, locate, physical_size,
        visible_size,
    },
    key::{FileId, FileKey, ProfileKey, broken, fill_random},
    read_ahead::AHEAD_BLOCKS,
};

/// A file on the disk. Offsets and sizes are the real ones.
pub trait RawFile {
    /// Reads until the buffer is full or the file ends.
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<usize>;
    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<()>;
    fn size(&self) -> io::Result<u64>;
    fn set_size(&self, size: u64) -> io::Result<()>;
}

/// What all handles of one file share while it is open. Every method gets a handle to work with.
#[derive(Default)]
pub struct Content {
    /// Held exclusively for changes, because they replace whole blocks.
    access: RwLock<()>,
    id: OnceLock<FileId>,
    key: OnceLock<FileKey>,
    memory: Mutex<Memory>,
}

thread_local! {
    /// Saves an allocation for each call.
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}
const MAX_KEPT_BUFFER: usize = 1 << 20;

impl std::fmt::Debug for Content {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Content(..)")
    }
}

impl Content {
    /// For a file that another process opened.
    pub fn received(id: FileId, key: FileKey) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            ..Self::default()
        }
    }

    /// Finds out the key. An empty file gets one if it is open for writing, so that every process
    /// that receives it knows that it has to be encrypted.
    pub fn prepare(
        &self,
        profile: &ProfileKey,
        file: &impl RawFile,
        can_write: bool,
    ) -> io::Result<()> {
        if self.key.get().is_some() {
            return Ok(());
        }
        let _writing = self.access.write().unwrap_or_else(PoisonError::into_inner);
        let mut start = [0; HEADER_BYTES];
        let length = file.read_at(&mut start, 0)?;
        let id = match header_start(start.get(..length).unwrap_or_default()) {
            HeaderStart::Encrypted(id) => id,
            HeaderStart::Empty if can_write => {
                let mut id = FileId::default();
                fill_random(&mut id)?;
                file.write_at(&header(&id), 0)?;
                id
            }
            HeaderStart::Empty => return Ok(()),
            HeaderStart::Foreign => return Err(broken()),
        };
        let key = FileKey::new(&*profile.for_file(&id)?)?;
        // Only one thread gets here.
        let _new = self.id.set(id).is_ok() && self.key.set(key).is_ok();
        Ok(())
    }

    /// Whether the key is known. Otherwise the file was empty and could only be read.
    pub fn is_ready(&self) -> bool {
        self.key.get().is_some()
    }

    pub fn id(&self) -> Option<&FileId> {
        self.id.get()
    }

    /// Another process gets a handle and may change the file from now on.
    pub fn share(&self) {
        let mut memory = self.memory();
        memory.is_shared = true;
        memory.forget();
    }

    pub fn size(&self, file: &impl RawFile) -> io::Result<u64> {
        let _reading = self.access.read().unwrap_or_else(PoisonError::into_inner);
        self.visible_size(file)
    }

    /// Returns less than asked for only at the end of the file.
    pub fn read(&self, file: &impl RawFile, output: &mut [u8], offset: u64) -> io::Result<usize> {
        let _reading = self.access.read().unwrap_or_else(PoisonError::into_inner);
        self.read_blocks(file, output, offset)
    }

    pub fn write(&self, file: &impl RawFile, bytes: &[u8], offset: u64) -> io::Result<()> {
        let _writing = self.access.write().unwrap_or_else(PoisonError::into_inner);
        let size = self.begin_change(file)?;
        self.write_blocks(file, bytes, offset, size)
    }

    /// Writes to the end and returns where that was.
    pub fn append(&self, file: &impl RawFile, bytes: &[u8]) -> io::Result<u64> {
        let _writing = self.access.write().unwrap_or_else(PoisonError::into_inner);
        let size = self.begin_change(file)?;
        self.write_blocks(file, bytes, size, size)?;
        Ok(size)
    }

    pub fn resize(&self, file: &impl RawFile, size: u64) -> io::Result<()> {
        let _writing = self.access.write().unwrap_or_else(PoisonError::into_inner);
        let old = self.begin_change(file)?;
        self.resize_blocks(file, old, size)
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn key(&self) -> io::Result<&FileKey> {
        self.key.get().ok_or_else(broken)
    }

    fn visible_size(&self, file: &impl RawFile) -> io::Result<u64> {
        let physical = file.size()?;
        if physical > 0 && self.key.get().is_none() {
            return Err(broken());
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
        memory.end = match text {
            Ok(text) => {
                if !memory.is_shared {
                    memory.last = Some((block, text.to_owned()));
                }
                End::Sound
            }
            Err(_) => End::Torn { block, physical },
        };
        Ok(memory.end)
    }

    /// Returns the size, after a torn end was cut off.
    fn begin_change(&self, file: &impl RawFile) -> io::Result<u64> {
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

    fn read_blocks(
        &self,
        file: &impl RawFile,
        output: &mut [u8],
        offset: u64,
    ) -> io::Result<usize> {
        let Some(last_byte) = u64::try_from(output.len())
            .ok()
            .and_then(|n| n.checked_sub(1))
        else {
            return Ok(0);
        };
        let Some(key) = self.key.get() else {
            return if file.size()? == 0 {
                Ok(0)
            } else {
                Err(broken())
            };
        };
        let (first, skipped) = locate(offset);
        let (mut last, _) = locate(offset + last_byte);
        let mut is_ahead = false;
        {
            let mut memory = self.memory();
            if let Some(length) = memory.copy(output, offset) {
                return Ok(length);
            }
            if !memory.is_shared && memory.ahead.follow(first, last) {
                last = first + AHEAD_BLOCKS - 1;
                is_ahead = true;
            }
        }
        let text = Self::open_blocks(key, file, first, last)?;
        let wanted = text.get(skipped..).unwrap_or_default();
        let length = wanted.len().min(output.len());
        for (output, byte) in output.iter_mut().zip(wanted) {
            *output = *byte;
        }
        if is_ahead {
            self.memory().ahead.keep(first, &text);
        }
        keep_buffer(text);
        Ok(length)
    }

    /// Returns the content of these blocks, or less if the file ends before.
    fn open_blocks(
        key: &FileKey,
        file: &impl RawFile,
        first: u64,
        last: u64,
    ) -> io::Result<Vec<u8>> {
        let count = usize::try_from(last - first + 1).map_err(|_| broken())?;
        let mut buffer = BUFFER.take();
        buffer.resize(count * SEALED_BYTES, 0);
        let length = file.read_at(&mut buffer, block_offset(first))?;
        buffer.truncate(length);
        // The blocks move together, over what each one has besides its content.
        let mut end = 0;
        for block in first..=last {
            let start = usize::try_from(block - first).map_err(|_| broken())? * SEALED_BYTES;
            let sealed_end = (start + SEALED_BYTES).min(length);
            if start + EXTRA_BYTES >= sealed_end {
                break;
            }
            let sealed = buffer.get_mut(start..sealed_end).unwrap_or_default();
            let Ok(text) = key.open_block(block, sealed) else {
                let is_last = file.size()? <= block_offset(block + 1);
                if is_last {
                    break;
                }
                return Err(broken());
            };
            let text_length = text.len();
            let text_start = start + NONCE_BYTES;
            buffer.copy_within(text_start..text_start + text_length, end);
            end += text_length;
        }
        buffer.truncate(end);
        Ok(buffer)
    }

    /// Returns a block as the file has it, with zeros behind its end.
    fn open_whole_block(&self, file: &impl RawFile, block: u64) -> io::Result<[u8; BLOCK_BYTES]> {
        let mut text = [0; BLOCK_BYTES];
        self.read_blocks(file, &mut text, block_start(block))?;
        Ok(text)
    }

    fn write_blocks(
        &self,
        file: &impl RawFile,
        bytes: &[u8],
        offset: u64,
        mut size: u64,
    ) -> io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        if offset > size {
            self.resize_blocks(file, size, offset)?;
            size = offset;
        }
        let key = self.key()?;
        let end = offset + u64::try_from(bytes.len()).map_err(|_| broken())?;
        let new_size = size.max(end);
        let ((first, _), (last, _)) = (locate(offset), locate(end - 1));
        let mut output = BUFFER.take();
        output.clear();
        let mut rest = bytes;
        let mut new_last = None;
        for block in first..=last {
            let start = block_start(block);
            let from = length_in(offset, block);
            let to = length_in(end, block);
            let mut text = if from > 0 || to < length_in(size, block) {
                self.open_whole_block(file, block)?
            } else {
                [0; BLOCK_BYTES]
            };
            let Some((part, after)) = rest.split_at_checked(to - from) else {
                return Err(broken());
            };
            rest = after;
            text.get_mut(from..to)
                .unwrap_or_default()
                .copy_from_slice(part);
            let text = text.get(..length_in(new_size, block)).unwrap_or_default();
            key.seal_block(block, text, &mut output)?;
            if start + BLOCK_BYTES as u64 > new_size {
                new_last = Some((block, text.to_owned()));
            }
        }
        self.memory().replace_last(None);
        file.write_at(&output, block_offset(first))?;
        self.memory().replace_last(new_last);
        keep_buffer(output);
        Ok(())
    }

    fn resize_blocks(&self, file: &impl RawFile, old: u64, new: u64) -> io::Result<()> {
        if new == old {
            return Ok(());
        }
        // The block at the shorter end gets another length. What follows is empty: blocks of zeros
        // stand for zeros.
        let (edge, within) = locate(old.min(new));
        let text = if within > 0 {
            Some(self.open_whole_block(file, edge)?)
        } else {
            None
        };
        self.memory().replace_last(None);
        if let Some(text) = text {
            let text = text.get(..length_in(new, edge)).unwrap_or_default();
            let mut sealed = Vec::with_capacity(SEALED_BYTES);
            self.key()?.seal_block(edge, text, &mut sealed)?;
            file.write_at(&sealed, block_offset(edge))?;
        }
        file.set_size(physical_size(new))
    }
}

fn keep_buffer(buffer: Vec<u8>) {
    if buffer.capacity() <= MAX_KEPT_BUFFER {
        BUFFER.set(buffer);
    }
}

#[cfg(test)]
mod tests;
