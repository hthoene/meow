//! Writes one JSON file on a thread of its own.

use std::{
    sync::mpsc::{Sender, channel},
    thread::{self, JoinHandle},
};

use serde::Serialize;
use tracing::error;

use crate::stored_file::StoredFile;

/// Keeps a file up to date without making the UI thread wait.
pub(crate) struct Writer<T> {
    /// What the file is about, for the log.
    subject: &'static str,
    contents: Option<Sender<T>>,
    thread: Option<JoinHandle<()>>,
}

impl<T: Serialize + Send + 'static> Writer<T> {
    pub(crate) fn new(file: StoredFile, subject: &'static str) -> Self {
        let (contents, received) = channel::<T>();
        let thread = thread::spawn(move || {
            let mut unsaved = None;
            while let Ok(first) = received.recv() {
                // Only the newest state matters if several arrived meanwhile.
                let newest = received.try_iter().last().unwrap_or(first);
                let is_saved = replace(&file, &newest, subject);
                unsaved = (!is_saved).then_some(newest);
            }
            // By now there may be space again.
            if let Some(unsaved) = unsaved {
                replace(&file, &unsaved, subject);
            }
        });
        Self {
            subject,
            contents: Some(contents),
            thread: Some(thread),
        }
    }

    pub(crate) fn save(&self, content: T) {
        let contents = self.contents.as_ref();
        if contents.is_none_or(|contents| contents.send(content).is_err()) {
            error!(subject = self.subject, "a file is no longer saved");
        }
    }
}

/// Returns whether it worked.
fn replace(file: &StoredFile, content: &impl Serialize, subject: &str) -> bool {
    let result = file.replace(content);
    if let Err(cause) = &result {
        error!(subject, kind = ?cause.kind(), "cannot save a file");
    }
    result.is_ok()
}

/// Waits until the last change is on the disk.
impl<T> Drop for Writer<T> {
    fn drop(&mut self) {
        self.contents = None;
        let ended = self.thread.take().map(JoinHandle::join);
        if ended.is_some_and(|ended| ended.is_err()) {
            error!(subject = self.subject, "a file is not saved");
        }
    }
}
