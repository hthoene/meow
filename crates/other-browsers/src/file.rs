//! Reads files that another browser may be changing right now.

use std::{
    fs::File,
    io::{self, ErrorKind, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use meow_sqlite::{Database, Source};

use crate::Error;

/// Much more than a file with bookmarks or settings needs, and little enough for the memory.
const MAX_BYTES: u64 = 64 * 1024 * 1024;
/// The log of a database is emptied long before that.
const MAX_LOG_BYTES: u64 = 512 * 1024 * 1024;
const ATTEMPTS: usize = 3;
const PAUSE: Duration = Duration::from_millis(250);
/// What tells one state of a database from the next: its header, and the one of its log.
const HEADER_BYTES: usize = 100;
const LOG_HEADER_BYTES: usize = 32;
/// Begins a journal while a change is being written.
const JOURNAL_MAGIC: [u8; 8] = [0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7];

pub(crate) struct Reader(File);

impl Source for Reader {
    fn read(&self, start: u64, length: usize) -> io::Result<Vec<u8>> {
        let mut file = &self.0;
        file.seek(SeekFrom::Start(start))?;
        let mut content = Vec::with_capacity(length);
        let length = u64::try_from(length).unwrap_or(u64::MAX);
        file.take(length).read_to_end(&mut content)?;
        Ok(content)
    }
}

/// None if there is no such file.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    read_up_to(path, MAX_BYTES)
}

fn read_up_to(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, Error> {
    let file = match File::open(path) {
        Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(None),
        file => file?,
    };
    let mut content = Vec::new();
    file.take(limit + 1).read_to_end(&mut content)?;
    let is_too_large = u64::try_from(content.len()).is_ok_and(|size| size > limit);
    if is_too_large {
        return Err(Error::TooLarge);
    }
    Ok(Some(content))
}

/// Lets `read` use a database. None if there is no such file.
///
/// The browser can change it meanwhile, and then it starts again. A browser that is always busy does not
/// keep Meow from reading: what does not fit together is left out.
pub(crate) fn with_database<T>(
    path: &Path,
    read: impl Fn(&Database<Reader>) -> Result<T, Error>,
) -> Result<Option<T>, Error> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let before = state(path);
        let file = match File::open(path) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(None),
            file => file?,
        };
        let log = read_up_to(&beside(path, "-wal"), MAX_LOG_BYTES)?;
        let database = Database::open(Reader(file), log.unwrap_or_default());
        let result = database.map_err(Error::from).and_then(|it| read(&it));
        let is_stable = !is_being_written(path) && state(path) == before;
        if is_stable || attempt == ATTEMPTS {
            return result.map(Some);
        }
        thread::sleep(PAUSE);
    }
}

fn state(path: &Path) -> [Vec<u8>; 2] {
    let log = beside(path, "-wal");
    [start(path, HEADER_BYTES), start(&log, LOG_HEADER_BYTES)]
}

fn is_being_written(path: &Path) -> bool {
    start(&beside(path, "-journal"), JOURNAL_MAGIC.len()) == JOURNAL_MAGIC
}

/// Empty if there is nothing to read.
fn start(path: &Path, length: usize) -> Vec<u8> {
    let read = File::open(path).and_then(|file| Reader(file).read(0, length));
    read.unwrap_or_default()
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(ending);
    path.into()
}
