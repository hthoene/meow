//! Downloads.

use std::path::PathBuf;

use crate::{
    error::Result,
    tabs::{TabId, Timestamp},
};

id! {
    /// A download.
    pub struct DownloadId;
}

names! {
    /// Progress of a download.
    #[derive(Default)]
    pub enum DownloadState {
        /// Data arrives.
        #[default]
        Running = "running",
        /// Paused, can be resumed.
        Paused = "paused",
        /// Complete.
        Finished = "finished",
        /// Cancelled by the user or a module.
        Cancelled = "cancelled",
        /// Failed, see [`DownloadInfo::error`].
        Failed = "failed",
    }
}

record! {
    /// State of a download at one moment.
    pub struct DownloadInfo {
        /// The download.
        id: DownloadId,
        /// Address it comes from.
        url: String,
        ;
        /// Progress.
        state: DownloadState,
        /// Where the file is or will be, once that is decided.
        path: Option<PathBuf>,
        /// MIME type.
        mime: String,
        /// Bytes received.
        received: u64,
        /// Size in bytes, if the server told.
        total: Option<u64>,
        /// Current speed in bytes per second.
        speed: u64,
        /// When it began.
        started: Timestamp,
        /// When it ended.
        ended: Option<Timestamp>,
        /// It can be resumed after a pause or failure.
        resumable: bool,
        /// Chromium classifies the file as dangerous, and the user has not accepted it.
        dangerous: bool,
        /// Tab it came from.
        tab: Option<TabId>,
        /// It belongs to a private window.
        private: bool,
        /// Why it failed, as Chromium's error name.
        error: Option<String>,
    }
}

names! {
    /// What to do when a file with that name exists.
    #[derive(Default)]
    pub enum FileConflict {
        /// Add a number to the new name.
        #[default]
        Rename = "rename",
        /// Replace the existing file.
        Overwrite = "overwrite",
        /// Ask the user.
        Ask = "ask",
    }
}

record! {
    /// A download to start.
    pub struct NewDownload {
        /// Address.
        url: String,
        ;
        /// File name, optionally with folders below the download folder. Chosen by the server by default.
        file_name: Option<String>,
        /// What to do when the file exists.
        conflict: FileConflict,
        /// Let the user choose the place.
        ask: bool,
    }
}

/// Sees and controls downloads. Needs [`Permission::Downloads`](crate::Permission::Downloads).
pub trait Downloads {
    /// Downloads since Meow started, the newest first.
    fn list(&self) -> Result<Vec<DownloadInfo>>;

    /// One download.
    fn get(&self, download: DownloadId) -> Result<DownloadInfo>;

    /// Starts a download.
    fn start(&self, download: NewDownload) -> Result<DownloadId>;

    /// Pauses a running download.
    fn pause(&self, download: DownloadId) -> Result<()>;

    /// Continues a paused or failed download.
    fn resume(&self, download: DownloadId) -> Result<()>;

    /// Cancels a download and removes its partial file.
    fn cancel(&self, download: DownloadId) -> Result<()>;

    /// Opens the finished file with its program. Refused while the file counts as dangerous.
    fn open(&self, download: DownloadId) -> Result<()>;

    /// Shows the file in the file manager.
    fn reveal(&self, download: DownloadId) -> Result<()>;
}
