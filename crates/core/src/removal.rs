//! Removes the folder of a deleted profile on a thread of its own while Meow runs.
//!
//! The engine only lets go of a profile some time after its last window. Until then it may write into
//! the folder again, and Windows keeps files that are still open. So the folder is removed as often as
//! it takes. [`Folders::remove_deleted_profiles`](crate::Folders::remove_deleted_profiles) does the rest
//! once the engine has ended.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{RecvTimeoutError, Sender, channel},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use tracing::{error, warn};

const PAUSE: Duration = Duration::from_millis(500);
/// Chromium closes a profile up to 25 seconds after it was opened.
const LONGEST_USE: Duration = Duration::from_secs(40);
const LONGEST_TRY: Duration = Duration::from_mins(3);

/// A running removal, which ends when this is dropped.
pub(crate) struct Removal {
    end: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Removal {
    pub(crate) fn start(folder: PathBuf) -> Self {
        let (end, ended) = channel();
        let thread = thread::spawn(move || {
            let start = Instant::now();
            loop {
                let is_gone = remove(&folder);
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

/// Returns whether nothing is left.
pub(crate) fn remove(folder: &Path) -> bool {
    match fs::remove_dir_all(folder) {
        Ok(()) => true,
        Err(cause) => cause.kind() == io::ErrorKind::NotFound,
    }
}
