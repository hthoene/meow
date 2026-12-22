//! Keeps settings in memory and in one JSON file.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use tracing::{error, warn};

use crate::writer::Writer;

/// Settings as they are in the file. It holds only what the user changed, so that everything else
/// follows the defaults of newer versions.
type Choices = Map<String, Value>;

/// What a [`Store`] can hold.
pub trait Configuration: Clone + Default + Serialize + DeserializeOwned {}

impl<T: Clone + Default + Serialize + DeserializeOwned> Configuration for T {}

/// Loads settings once and writes changes on a thread of its own.
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct Store<T> {
    current: T,
    choices: Choices,
    /// None if nothing is saved.
    writer: Option<Writer<Choices>>,
}

impl<T: Configuration> Store<T> {
    /// Reads the file. A missing or unreadable one leads to the defaults.
    pub(crate) fn open(path: PathBuf) -> Self {
        let (current, choices) = load(&path);
        Self {
            current,
            choices,
            writer: Some(Writer::new(path, "settings")),
        }
    }

    /// Only reads the file.
    pub fn read(path: &Path) -> T {
        load(path).0
    }

    /// Forgets everything in the end.
    pub(crate) fn temporary(current: T) -> Self {
        Self {
            current,
            choices: Choices::new(),
            writer: None,
        }
    }

    /// Returns what `change` returns.
    pub(crate) fn update<R>(&mut self, change: impl FnOnce(&mut T) -> R) -> R {
        let before = self.current.clone();
        let result = change(&mut self.current);
        if record_changes(&mut self.choices, &before, &self.current).is_err() {
            error!("cannot store the changed settings");
        } else if let Some(writer) = &self.writer {
            writer.save(self.choices.clone());
        }
        result
    }
}

impl<T> Store<T> {
    pub fn get(&self) -> &T {
        &self.current
    }
}

fn load<T: Configuration>(path: &Path) -> (T, Choices) {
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

fn parse<T: Configuration>(text: &str) -> serde_json::Result<(T, Choices)> {
    let choices = serde_json::from_str::<Choices>(text)?;
    let settings = T::deserialize(Value::Object(choices.clone()))?;
    Ok((settings, choices))
}

/// Keeps a changed value even if it equals the default, because the user chose it.
fn record_changes(
    choices: &mut Choices,
    before: &impl Serialize,
    after: &impl Serialize,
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

#[cfg(test)]
mod tests {
    use meow_ui_protocol::ColorMode;
    use serde_json::json;

    use super::*;
    use crate::Settings;

    #[test]
    fn saved_settings_are_loaded_again_and_damaged_ones_ignored() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let mut store = Store::<Settings>::open(path.clone());
        assert!(*store.get() == Settings::default());

        store.update(|settings| settings.appearance.mode = ColorMode::PitchBlack);
        let settings = store.get().clone();
        drop(store);
        assert!(load::<Settings>(&path).0 == settings);

        fs::write(&path, "{").unwrap();
        assert!(load::<Settings>(&path).0 == Settings::default());
    }

    #[test]
    fn only_choices_of_the_user_are_stored() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let mut store = Store::<Settings>::open(path.clone());
        store.update(|settings| settings.privacy.detect_network_sign_in = true);
        store.update(|settings| settings.privacy.detect_network_sign_in = false);
        drop(store);
        let stored = serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(stored, json!({"privacy": {"detectNetworkSignIn": false}}));

        Store::<Settings>::open(path.clone())
            .update(|settings| settings.privacy.detect_network_sign_in = true);
        assert!(load::<Settings>(&path).0.privacy.detect_network_sign_in);
    }
}
