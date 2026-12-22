use std::fmt;

use serde::{Deserialize, Serialize};

/// Identifies a download within its profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DownloadId(pub u32);

/// Why Chromium holds a file back until the user decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Danger {
    /// Files of this type can harm the computer.
    FileType,
    /// The file or where it comes from is known to be harmful.
    Harmful,
    /// It came over a connection that others can change.
    Insecure,
}

/// Why a download failed, as far as it helps the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum DownloadFailure {
    Network,
    /// The website does not provide the file, or not to this user.
    Website,
    DiskFull,
    /// The file cannot be written.
    Disk,
    /// The system or Chromium does not allow it.
    Blocked,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DownloadState {
    Running,
    Paused,
    /// The file is there but cannot be used before the user keeps it.
    Dangerous {
        danger: Danger,
    },
    Finished,
    /// It was finished, but the file is gone.
    Missing,
    Cancelled,
    Failed {
        cause: DownloadFailure,
    },
}

/// One download. `Debug` hides the name to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: DownloadId,
    /// Name of the file.
    pub name: String,
    pub state: DownloadState,
    #[cfg_attr(test, ts(type = "number"))]
    pub received_bytes: u64,
    /// `None` if the server did not tell.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub total_bytes: Option<u64>,
    /// `None` if nobody can tell.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub seconds_left: Option<u64>,
}

impl fmt::Debug for Download {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Download")
            .field("id", &self.id)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

/// What the user can do with one download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum DownloadAction {
    Pause,
    Resume,
    /// Stops it and deletes what is there.
    Cancel,
    /// Accepts a dangerous file.
    Keep,
    /// Deletes a dangerous file.
    Discard,
    /// Continues a download that failed, or starts it again.
    Retry,
    /// Opens the finished file.
    Open,
    /// Shows the finished file in its folder.
    Reveal,
    /// Takes it out of the list. The file stays.
    Remove,
}

/// When the toolbar has a button for downloads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum DownloadButton {
    /// As long as there are downloads in the list.
    #[default]
    Automatic,
    Always,
}

/// What the user configured about downloads. This is also the stored form, so new fields need a default.
/// `Debug` hides the folder.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct DownloadSettings {
    /// `None` stands for the folder of the system.
    pub folder: Option<String>,
    /// Asks where to save each file.
    pub ask: bool,
    pub button: DownloadButton,
}

impl fmt::Debug for DownloadSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DownloadSettings")
            .field("ask", &self.ask)
            .field("button", &self.button)
            .finish_non_exhaustive()
    }
}
