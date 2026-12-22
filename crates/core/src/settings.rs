//! What the user configured, stored as one JSON file.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{Sender, channel},
    thread::{self, JoinHandle},
};

use meow_ui_protocol::{Appearance, ColorMode, ExtensionSettings, Privacy};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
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
    pub extensions: ExtensionSettings,
    /// Whether the user wants to use an extension from another program, by its identifier.
    pub(crate) extension_decisions: BTreeMap<String, bool>,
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
            extensions: ExtensionSettings::default(),
            extension_decisions: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn is_dark(&self) -> bool {
        self.appearance.mode != ColorMode::Light
    }
}

/// Settings as they are in the file.
type Choices = Map<String, Value>;

/// The first format held every value, whether the user had changed it or not.
const FORMAT_WITH_CHOICES: u32 = 1;

/// The file. It holds only what the user changed, so that everything else follows the defaults of
/// newer versions.
#[derive(Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    format: u32,
    #[serde(flatten)]
    choices: Choices,
}

/// Loads the settings once and writes changes on a thread of its own.
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct SettingsStore {
    current: Settings,
    choices: Choices,
    changes: Option<Sender<Choices>>,
    writer: Option<JoinHandle<()>>,
}

impl SettingsStore {
    /// Reads the file. A missing or unreadable one leads to the defaults.
    pub fn open(path: PathBuf) -> Self {
        let (current, choices) = load(&path);
        let (changes, received) = channel::<Choices>();
        let writer = thread::spawn(move || {
            while let Ok(first) = received.recv() {
                // Only the newest state matters if several arrived meanwhile.
                let newest = received.try_iter().last().unwrap_or(first);
                if let Err(cause) = save(&path, newest) {
                    error!(kind = ?cause.kind(), "cannot save the settings");
                }
            }
        });
        Self {
            current,
            choices,
            changes: Some(changes),
            writer: Some(writer),
        }
    }

    pub fn get(&self) -> &Settings {
        &self.current
    }

    pub(crate) fn update(&mut self, change: impl FnOnce(&mut Settings)) {
        let before = self.current.clone();
        change(&mut self.current);
        if record_changes(&mut self.choices, &before, &self.current).is_err() {
            error!("cannot store the changed settings");
            return;
        }
        let changes = self.changes.as_ref();
        if changes.is_none_or(|changes| changes.send(self.choices.clone()).is_err()) {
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

fn load(path: &Path) -> (Settings, Choices) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(cause) => {
            if cause.kind() != io::ErrorKind::NotFound {
                warn!(kind = ?cause.kind(), "cannot read the settings, using the defaults");
            }
            return Default::default();
        }
    };
    parse(&text).unwrap_or_else(|_| {
        warn!("the settings are damaged, using the defaults");
        Default::default()
    })
}

fn parse(text: &str) -> serde_json::Result<(Settings, Choices)> {
    let stored = serde_json::from_str::<Stored>(text)?;
    let choices = if stored.format < FORMAT_WITH_CHOICES {
        let settings = Settings::deserialize(Value::Object(stored.choices))?;
        let mut choices = Choices::new();
        record_changes(&mut choices, &defaults_of_first_format(), &settings)?;
        choices
    } else {
        stored.choices
    };
    let settings = Settings::deserialize(Value::Object(choices.clone()))?;
    Ok((settings, choices))
}

/// Values that equal these were not chosen by the user.
fn defaults_of_first_format() -> Settings {
    let mut settings = Settings::default();
    settings.privacy.safe_browsing = true;
    settings
}

/// Keeps a changed value even if it equals the default, because the user chose it.
fn record_changes(
    choices: &mut Choices,
    before: &Settings,
    after: &Settings,
) -> serde_json::Result<()> {
    let before = serde_json::from_value(serde_json::to_value(before)?)?;
    let after = serde_json::from_value(serde_json::to_value(after)?)?;
    record_changed_values(choices, &before, &after);
    Ok(())
}

fn record_changed_values(choices: &mut Choices, before: &Choices, after: &Choices) {
    for key in before.keys().filter(|key| !after.contains_key(*key)) {
        choices.remove(key);
    }
    for (key, new) in after {
        match (before.get(key), new) {
            (Some(old), new) if old == new => {}
            (Some(Value::Object(old)), Value::Object(new)) => {
                let inner = choices
                    .entry(key.as_str())
                    .or_insert_with(|| Map::new().into());
                if let Value::Object(inner) = inner {
                    record_changed_values(inner, old, new);
                }
            }
            _ => {
                choices.insert(key.clone(), new.clone());
            }
        }
    }
}

/// Replaces the file in one step, so that a crash never leaves half of it.
fn save(path: &Path, choices: Choices) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let stored = Stored {
        format: FORMAT_WITH_CHOICES,
        choices,
    };
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(&stored)?)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn saved_settings_are_loaded_again_and_damaged_ones_ignored() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let mut store = SettingsStore::open(path.clone());
        assert!(*store.get() == Settings::default());

        store.update(|settings| settings.appearance.mode = ColorMode::PitchBlack);
        let settings = store.get().clone();
        drop(store);
        assert!(load(&path).0 == settings);

        fs::write(&path, "{").unwrap();
        assert!(load(&path).0 == Settings::default());
    }

    #[test]
    fn only_choices_of_the_user_are_stored() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let mut store = SettingsStore::open(path.clone());
        store.update(|settings| settings.privacy.safe_browsing = true);
        store.update(|settings| settings.privacy.safe_browsing = false);
        drop(store);
        let stored = serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            stored,
            json!({"format": 1, "privacy": {"safeBrowsing": false}})
        );

        SettingsStore::open(path.clone()).update(|settings| settings.privacy.safe_browsing = true);
        assert!(load(&path).0.privacy.safe_browsing);
    }

    #[test]
    fn the_first_format_keeps_choices_and_gets_new_defaults() {
        let mut old = defaults_of_first_format();
        old.privacy.check_spelling = false;
        let (settings, choices) = parse(&serde_json::to_string(&old).unwrap()).unwrap();
        assert!(!settings.privacy.safe_browsing);
        assert!(!settings.privacy.check_spelling);
        assert_eq!(
            Value::Object(choices),
            json!({"privacy": {"checkSpelling": false}})
        );
    }
}
