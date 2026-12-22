//! What the core and the engine tell each other about downloads.

use std::path::PathBuf;

use meow_ui_protocol::{Danger, DownloadFailure, DownloadId, TabId};

/// State of a download at one moment.
#[derive(Clone, PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "addresses and names must not be printed"
)]
pub struct DownloadReport {
    pub id: DownloadId,
    /// Before redirects, so that it can be loaded again.
    pub address: String,
    /// Name of the file.
    pub name: String,
    pub mime: String,
    /// Known once the file is complete.
    pub path: Option<PathBuf>,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
    pub bytes_per_second: u64,
    pub status: DownloadStatus,
    /// The tab it came from.
    pub tab: Option<TabId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    Running,
    Paused,
    /// Chromium waits for [`DownloadRequest::Accept`] or [`DownloadRequest::Cancel`].
    Dangerous(Danger),
    Finished,
    Cancelled,
    Failed {
        cause: DownloadFailure,
        /// Chromium's name, such as `NETWORK_FAILED`.
        error: &'static str,
        /// [`DownloadRequest::Resume`] continues it.
        is_resumable: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadRequest {
    Pause,
    Resume,
    /// Deletes what is there.
    Cancel,
    /// The user wants the file although it is dangerous.
    Accept,
}
