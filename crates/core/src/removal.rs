//! Removes the data of a deleted profile on a thread of its own while Meow runs.
//!
//! The engine only lets go of a profile some time after its last window. Until then it may write into
//! the folder again, and Windows keeps files that are still open. So everything is removed as often as
//! it takes. [`Folders::remove_deleted_profiles`](crate::Folders::remove_deleted_profiles) does the rest
//! once the engine has ended.

use std::{
    fs, io,
    path::PathBuf,
    sync::mpsc::{RecvTimeoutError, Sender, channel},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use tracing::{error, warn};

const PAUSE: Duration = Duration::from_millis(500);
/// Chromium closes a profile up to 25 seconds after it was opened.
const LONGEST_USE: Duration = Duration::from_secs(40);
const LONGEST_TRY: Duration = Duration::from_mins(3);
const LAST_PAUSE: Duration = Duration::from_millis(50);
/// Longer than the processes of the engine and virus scanners need to let go of files, and short enough
/// for the end of Meow.
const LONGEST_LAST_TRY: Duration = Duration::from_secs(3);

/// A running removal, which ends when this is dropped.
pub(crate) struct Removal {
    end: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Removal {
    /// Does something else `first`, which can take a while as well.
    pub(crate) fn start(paths: Vec<PathBuf>, first: impl FnOnce() + Send + 'static) -> Self {
        let (end, ended) = channel();
        let thread = thread::spawn(move || {
            first();
            let start = Instant::now();
            loop {
                let is_gone = remove(&paths).is_ok();
                let elapsed = start.elapsed();
                if is_gone && elapsed > LONGEST_USE {
                    return;
                }
                if elapsed > LONGEST_TRY {
                    warn!("data of a deleted profile stays until Meow ends");
                    return;
                }
                if ended.recv_timeout(PAUSE) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
        Self {
            end: Some(end),
            thread: Some(thread),
        }
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Removal {
    fn drop(&mut self) {
        self.end = None;
        let ended = self.thread.take().map(JoinHandle::join);
        if ended.is_some_and(|ended| ended.is_err()) {
            error!("the removal of a deleted profile failed");
        }
    }
}

/// Removes everything after the engine has ended. Its other processes end a moment later, and Windows
/// keeps their files until then.
pub(crate) fn finish(paths: &[PathBuf]) -> io::Result<()> {
    let end = Instant::now() + LONGEST_LAST_TRY;
    loop {
        let removed = remove(paths);
        if removed.is_ok() || Instant::now() >= end {
            return removed;
        }
        thread::sleep(LAST_PAUSE);
    }
}

/// Succeeds if nothing is left. Tries all of them, not only up to the first one that stays.
fn remove(paths: &[PathBuf]) -> io::Result<()> {
    let mut result = Ok(());
    for path in paths {
        let removed = if path.is_file() {
            fs::remove_file(path)
        } else {
            fs::remove_dir_all(path)
        };
        match removed {
            Err(cause) if cause.kind() != io::ErrorKind::NotFound => result = Err(cause),
            _ => {}
        }
    }
    result
}
