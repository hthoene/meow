//! What the user configured, stored as one JSON file.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{Sender, channel},
    thread::{self, JoinHandle},
};

use meow_ui_protocol::{Appearance, ColorMode, Privacy};
use serde::{Deserialize, Serialize};
use tracing::{error, warn};

use crate::modules::Values;

/// Settings of the user. New fields need a default, because older files do not have them.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct Settings {
    pub appearance: Appearance,
    /// Where the address bar searches. The encoded search terms are appended.
    pub search_address: String,
    pub new_tab_address: String,
    /// Otherwise an empty tab takes the place of the last one.
    pub close_window_with_last_tab: bool,
    /// Changed settings of the modules, by the identifier of the module.
    pub(crate) modules: BTreeMap<String, Values>,
    pub updates: UpdateSettings,
    pub privacy: Privacy,
}

/// How Meow gets new versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateSettings {
    pub mode: UpdateMode,
    /// Which releases to follow, for example `stable` or `beta`.
    pub channel: String,
    pub check_interval_hours: u32,
    /// Leaves the rest of the connection to the pages. 0 means no limit.
    pub max_kilobytes_per_second: u32,
    /// Where to load releases from instead of the official place.
    pub address: Option<String>,
}

/// What Meow does about a new version. It is used after the next restart in any case.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateMode {
    #[default]
    Automatic,
    Notify,
    Off,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            mode: UpdateMode::default(),
            channel: "stable".to_owned(),
            check_interval_hours: 4,
            max_kilobytes_per_second: 1000,
            address: None,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            search_address: "https://www.google.com/search?q=".to_owned(),
            new_tab_address: "about:blank".to_owned(),
            close_window_with_last_tab: true,
            modules: BTreeMap::new(),
            updates: UpdateSettings::default(),
            privacy: Privacy::default(),
        }
    }
}

impl Settings {
    pub fn is_dark(&self) -> bool {
        self.appearance.mode != ColorMode::Light
    }
}

/// Loads the settings once and writes changes on a thread of its own.
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct SettingsStore {
    current: Settings,
    changes: Option<Sender<Settings>>,
    writer: Option<JoinHandle<()>>,
}

impl SettingsStore {
    /// Reads the file. A missing or unreadable one leads to the defaults.
    pub fn open(path: PathBuf) -> Self {
        let current = load(&path);
        let (changes, received) = channel::<Settings>();
        let writer = thread::spawn(move || {
            while let Ok(first) = received.recv() {
                // Only the newest state matters if several arrived meanwhile.
                let newest = received.try_iter().last().unwrap_or(first);
                if let Err(cause) = save(&path, &newest) {
                    error!(kind = ?cause.kind(), "cannot save the settings");
                }
            }
        });
        Self {
            current,
            changes: Some(changes),
            writer: Some(writer),
        }
    }

    pub fn get(&self) -> &Settings {
        &self.current
    }

    pub(crate) fn update(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.current);
        let changes = self.changes.as_ref();
        if changes.is_none_or(|changes| changes.send(self.current.clone()).is_err()) {
            error!("the settings are no longer saved");
        }
    }
}

/// Waits until the last change is on the disk.
impl Drop for SettingsStore {
    fn drop(&mut self) {
        self.changes = None;
        if self
            .writer
            .take()
            .is_some_and(|writer| writer.join().is_err())
        {
            error!("the settings are not saved");
        }
    }
}

fn load(path: &Path) -> Settings {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Settings::default(),
        Err(cause) => {
            warn!(kind = ?cause.kind(), "cannot read the settings, using the defaults");
            return Settings::default();
        }
    };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        warn!("the settings are damaged, using the defaults");
        Settings::default()
    })
}

/// Replaces the file in one step, so that a crash never leaves half of it.
fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use super::*;

    #[test]
    fn saved_settings_are_loaded_again_and_damaged_ones_ignored() {
        let folder = env::temp_dir().join(format!("meow-settings-{}", process::id()));
        let path = folder.join("settings.json");
        assert!(load(&path) == Settings::default());

        let mut settings = Settings::default();
        settings.appearance.mode = ColorMode::PitchBlack;
        save(&path, &settings).unwrap();
        assert!(load(&path) == settings);

        fs::write(&path, "{").unwrap();
        assert!(load(&path) == Settings::default());
        fs::remove_dir_all(folder).unwrap();
    }
}
