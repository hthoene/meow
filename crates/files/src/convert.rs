//! Copies all files of a profile between a readable and an encrypted folder.

use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    thread,
};

use tracing::warn;

use crate::{
    block::BLOCK_BYTES,
    files::{Files, OpenFile},
    protected::sync_folder,
};

/// A multiple of a block, so that no block is encrypted twice.
const CHUNK_BYTES: usize = 256 * BLOCK_BYTES;
/// They mostly wait for the disk, which gets faster if many ask at once.
const THREADS: usize = 32;
/// Folders of Chromium with thousands of files that it loads again if they are damaged.
const CACHES: [&str; 5] = [
    "Cache",
    "Code Cache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "GPUCache",
];

/// How much of a profile is converted.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
}

impl Progress {
    /// Up to 100.
    pub fn percent(&self) -> u8 {
        let (done, total) = (self.done.load(Relaxed), self.total.load(Relaxed));
        let percent = (done * 100).checked_div(total).unwrap_or_default();
        u8::try_from(percent.min(100)).unwrap_or(100)
    }
}

/// Everything except for caches is on the disk once this returns. What a power loss has damaged in an
/// encrypted file becomes zeros, because nobody can read it any more and the rest must not be lost.
pub(crate) fn convert(from: &Files, to: &Files, progress: &Progress) -> io::Result<()> {
    let mut found = Found::default();
    find(from, Path::new(""), &mut found)?;
    for folder in &found.folders {
        to.create_folder(folder)?;
    }
    progress.total.store(found.size, Relaxed);
    let waiting = Mutex::new(found.files);
    let next = || {
        let mut waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.pop()
    };
    let work = || {
        while let Some(path) = next() {
            copy(from, to, &path, progress)?;
        }
        Ok(())
    };
    thread::scope(|scope| {
        let workers: Vec<_> = (0..THREADS).map(|_| scope.spawn(work)).collect();
        let mut result = Ok(());
        for worker in workers {
            let ended = worker.join();
            result = result.and(ended.unwrap_or_else(|_| Err(io::Error::other("no result"))));
        }
        result
    })?;
    for folder in &found.folders {
        sync_folder(&to.path(folder)?);
    }
    to.encryption()
        .map_or(Ok(()), |encryption| encryption.folder.sync_long_names())
}

#[derive(Default)]
struct Found {
    /// Each one after the folder that contains it.
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
    size: u64,
}

fn find(files: &Files, folder: &Path, found: &mut Found) -> io::Result<()> {
    found.folders.push(folder.to_owned());
    for entry in files.entries(folder)? {
        let path = folder.join(entry.name);
        if entry.is_folder {
            find(files, &path, found)?;
        } else {
            found.size += files.size(&path)?;
            found.files.push(path);
        }
    }
    Ok(())
}

fn copy(from: &Files, to: &Files, path: &Path, progress: &Progress) -> io::Result<()> {
    let source = match from.open(path) {
        Err(cause) if cause.kind() == io::ErrorKind::InvalidData => {
            warn!("a damaged file of a profile is left out");
            return Ok(());
        }
        source => source?,
    };
    let target = to.create(path)?;
    let mut buffer = vec![0; CHUNK_BYTES.min(size(&source)?)];
    let mut offset = 0;
    loop {
        let length = source.read_at(&mut buffer, offset)?;
        let Some(chunk) = buffer.get(..length).filter(|chunk| !chunk.is_empty()) else {
            break;
        };
        target.write_at(chunk, offset)?;
        let length = u64::try_from(length).map_err(|_| io::ErrorKind::FileTooLarge)?;
        offset += length;
        progress.done.fetch_add(length, Relaxed);
    }
    if offset < source.size()? {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    // Chromium sorts its cache by these times.
    let modified = source.disk.0.metadata()?.modified()?;
    target.disk.0.set_modified(modified)?;
    // For small files, this takes far longer than everything else.
    if CACHES.iter().any(|cache| path.starts_with(cache)) {
        return Ok(());
    }
    target.disk.0.sync_all()
}

/// At least one block, so that reading always gets on.
fn size(file: &OpenFile) -> io::Result<usize> {
    let size = usize::try_from(file.size()?).unwrap_or(usize::MAX);
    Ok(size
        .max(1)
        .checked_next_multiple_of(BLOCK_BYTES)
        .unwrap_or(usize::MAX))
}
