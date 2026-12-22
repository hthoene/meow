//! The settings that modules declare, and their values.

use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use meow_module_api::{
    Error, Manifest, Result,
    contribute::{Setting, SettingsArea},
    settings::{SettingKind, SettingValue},
};
use meow_ui_protocol as protocol;
use tracing::warn;

/// Values of one module that differ from the default.
pub(crate) type Values = BTreeMap<String, SettingValue>;

/// The settings of a module, shared between its threads and the UI thread.
pub(crate) struct ModuleOptions {
    declared: Vec<Setting>,
    values: Mutex<Values>,
}

impl ModuleOptions {
    pub(crate) fn new(declared: Vec<Setting>, values: Values) -> Self {
        Self {
            declared,
            values: Mutex::new(values),
        }
    }

    pub(crate) fn get(&self, key: &str) -> Result<SettingValue> {
        let setting = self.find(key)?;
        let values = self.values();
        let stored = values.get(key).filter(|value| setting.kind.accepts(value));
        Ok(stored.map_or_else(|| setting.kind.default_value(), Clone::clone))
    }

    /// Returns whether the value is another one now.
    pub(crate) fn set(&self, key: &str, value: SettingValue) -> Result<bool> {
        let setting = self.find(key)?;
        if !setting.kind.accepts(&value) {
            return Err(Error::invalid(format!("setting `{key}` rejects the value")));
        }
        if self.get(key)? == value {
            return Ok(false);
        }
        if setting.kind.default_value() == value {
            self.values().remove(key);
        } else {
            self.values().insert(key.to_owned(), value);
        }
        Ok(true)
    }

    /// Returns to the default. Returns whether the value is another one now.
    pub(crate) fn reset(&self, key: &str) -> Result<bool> {
        let default = self.find(key)?.kind.default_value();
        self.set(key, default)
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.declared.iter().map(|setting| &*setting.key)
    }

    /// What has to be stored.
    pub(crate) fn changed_values(&self) -> Values {
        self.values().clone()
    }

    /// The form the interface shows, in the language of `manifest`.
    pub(crate) fn describe(
        &self,
        manifest: Manifest,
        buttons: Vec<protocol::ModuleButtonChoice>,
    ) -> protocol::ModuleSettings {
        let settings = manifest.contributes.settings.into_iter();
        protocol::ModuleSettings {
            settings: settings
                .filter_map(|setting| self.describe_setting(setting))
                .collect(),
            id: manifest.id,
            name: manifest.name,
            description: manifest.description,
            area: match manifest.contributes.settings_area {
                SettingsArea::Tabs => protocol::SettingsArea::Tabs,
                _ => protocol::SettingsArea::Own,
            },
            buttons,
        }
    }

    fn describe_setting(&self, setting: Setting) -> Option<protocol::ModuleSetting> {
        let value = self.get(&setting.key).ok().and_then(to_protocol);
        let default = to_protocol(setting.kind.default_value());
        let (Some(value), Some(default), Some(control)) = (value, default, control(setting.kind))
        else {
            warn!(key = setting.key, "the interface cannot show this setting");
            return None;
        };
        Some(protocol::ModuleSetting {
            key: setting.key,
            title: setting.title,
            description: setting.description,
            section: setting.section,
            needs: setting.needs,
            control,
            value,
            default,
        })
    }

    fn find(&self, key: &str) -> Result<&Setting> {
        let mut declared = self.declared.iter();
        declared
            .find(|setting| setting.key == key)
            .ok_or_else(|| Error::not_found(&format!("setting `{key}`")))
    }

    fn values(&self) -> MutexGuard<'_, Values> {
        self.values.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn control(kind: SettingKind) -> Option<protocol::SettingControl> {
    Some(match kind {
        SettingKind::Toggle { .. } => protocol::SettingControl::Toggle,
        SettingKind::Integer { min, max, .. } => protocol::SettingControl::Integer { min, max },
        SettingKind::Text { .. } => protocol::SettingControl::Text,
        SettingKind::Choice { options, .. } => protocol::SettingControl::Choice {
            options: options
                .into_iter()
                .map(|option| protocol::SettingOption {
                    value: option.value,
                    title: option.title,
                })
                .collect(),
        },
        SettingKind::List { .. } => protocol::SettingControl::List,
        SettingKind::Color { .. } => protocol::SettingControl::Color,
        _ => return None,
    })
}

fn to_protocol(value: SettingValue) -> Option<protocol::SettingValue> {
    Some(match value {
        SettingValue::Bool(value) => protocol::SettingValue::Bool(value),
        SettingValue::Integer(value) => protocol::SettingValue::Integer(value),
        SettingValue::Text(value) => protocol::SettingValue::Text(value),
        SettingValue::List(value) => protocol::SettingValue::List(value),
        _ => return None,
    })
}

pub(crate) fn from_protocol(value: protocol::SettingValue) -> SettingValue {
    match value {
        protocol::SettingValue::Bool(value) => value.into(),
        protocol::SettingValue::Integer(value) => value.into(),
        protocol::SettingValue::Text(value) => value.into(),
        protocol::SettingValue::List(value) => value.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_value_that_no_longer_fits_counts_as_unset() {
        let kind = SettingKind::Integer {
            default: 5,
            min: 1,
            max: 9,
        };
        let stored = Values::from([("size".to_owned(), 20.into())]);
        let options = ModuleOptions::new(vec![Setting::new("size", "Size", kind)], stored);

        assert_eq!(options.get("size").unwrap(), 5.into());
        assert!(options.set("size", 0.into()).is_err());
        assert!(options.set("size", 9.into()).unwrap());
        assert!(!options.set("size", 9.into()).unwrap());
        assert!(options.reset("size").unwrap());
        assert!(options.changed_values().is_empty());
        assert!(options.get("other").is_err());
    }
}
