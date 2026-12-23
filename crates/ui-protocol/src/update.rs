use serde::{Deserialize, Serialize};

/// How Meow gets new versions. It applies to the installation, so to all profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateSettings {
    pub mode: UpdateMode,
    pub channel: UpdateChannel,
    pub check_interval_hours: u32,
    /// Leaves the rest of the connection to the pages. 0 means no limit.
    pub max_kilobytes_per_second: u32,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            mode: UpdateMode::default(),
            channel: UpdateChannel::default(),
            check_interval_hours: 4,
            max_kilobytes_per_second: 1000,
        }
    }
}

/// What Meow does about a new version. It is used after the next restart in any case.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum UpdateMode {
    /// Downloads it.
    #[default]
    Automatic,
    /// Tells the user, who starts the download.
    Notify,
    /// Does not look for one.
    Off,
}

/// Which releases to follow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

/// What is known about a new version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum UpdateStatus {
    /// Nothing worth telling.
    #[default]
    Unknown,
    /// This Meow cannot update itself.
    Impossible {
        obstacle: UpdateObstacle,
    },
    /// The user asked and has to wait for the answer.
    Checking,
    UpToDate,
    /// There is a new version that has not been downloaded.
    Available {
        version: String,
    },
    Downloading {
        version: String,
    },
    /// The next start uses this version.
    Ready {
        version: String,
    },
    /// What the user asked for failed: the download of this version, or already the check.
    Failed {
        version: Option<String>,
    },
}

/// Why Meow cannot update itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum UpdateObstacle {
    /// There are no releases for this system that could be installed over each other.
    System,
    /// Meow does not run from a folder that its installer created.
    NotInstalled,
    /// The folder of the installation cannot be changed.
    NoAccess,
    /// This build does not know whose releases to trust.
    NoKey,
}

/// Everything the interface shows about updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Updates {
    /// The version that is running.
    pub version: String,
    pub settings: UpdateSettings,
    pub status: UpdateStatus,
    /// Whether a private window is open, which does not come back after a restart.
    pub closes_private_window: bool,
}
