//! The settings that modules declare, and their values.

use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use meow_module_api::{
    Error, Manifest, Result,
    contribute::{Setting, SettingsArea},
    settings::{SettingKind, SettingValue, TimeUnit, units_between},
};
use meow_ui_protocol as protocol;
use tracing::warn;

use super::{
    allowance::{Allowance, Kept},
    weight::Weight,
};

/// Values of one module that differ from the default.
pub(crate) type Values = BTreeMap<String, SettingValue>;

/// The settings of a module, shared between its threads and the UI thread.
pub(crate) struct ModuleOptions {
    declared: Vec<Setting>,
    stored: Mutex<Stored>,
}

struct Stored {
    values: Values,
    kept: Kept,
}

impl ModuleOptions {
    pub(crate) fn new(declared: Vec<Setting>, values: Values, allowance: &Allowance) -> Self {
        let kept = allowance.count(weight(&values));
        Self {
            declared,
            stored: Mutex::new(Stored { values, kept }),
        }
    }

    pub(crate) fn get(&self, key: &str) -> Result<SettingValue> {
        let setting = self.find(key)?;
        let stored = self.stored();
        let stored = stored.values.get(key);
        let stored = stored.filter(|value| setting.kind.accepts(value));
        Ok(stored.map_or_else(|| setting.kind.default_value(), Clone::clone))
    }

    /// Sets what the user chose. Returns whether the value is another one now.
    pub(crate) fn set(&self, key: &str, value: SettingValue) -> Result<bool> {
        self.change(key, value, |kept, weight| {
            kept.set(weight);
            Ok(())
        })
    }

    /// Like [`Self::set`], but an add-on can only do that within its allowance.
    pub(crate) fn set_within_limit(&self, key: &str, value: SettingValue) -> Result<bool> {
        self.change(key, value, Kept::resize)
    }

    fn change(
        &self,
        key: &str,
        value: SettingValue,
        count: impl FnOnce(&mut Kept, usize) -> Result<()>,
    ) -> Result<bool> {
        let setting = self.find(key)?;
        if !setting.kind.accepts(&value) {
            return Err(Error::invalid(format!("setting `{key}` rejects the value")));
        }
        if self.get(key)? == value {
            return Ok(false);
        }
        let stored = &mut *self.stored();
        let former = stored.values.get(key).map_or_default(Weight::weight);
        let others = weight(&stored.values) - former;
        if setting.kind.default_value() == value {
            stored.kept.set(others);
            stored.values.remove(key);
        } else {
            count(&mut stored.kept, others + value.weight())?;
            stored.values.insert(key.to_owned(), value);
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
        self.stored().values.clone()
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

    fn stored(&self) -> MutexGuard<'_, Stored> {
        self.stored.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Without the keys, of which there are only as many as the manifest declares.
fn weight(values: &Values) -> usize {
    values.values().map(Weight::weight).sum()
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
        SettingKind::TimeSpan { min, max, .. } => protocol::SettingControl::TimeSpan {
            units: units_between(min, max)
                .filter_map(|(unit, min, max)| {
                    let unit = match unit {
                        TimeUnit::Minutes => protocol::TimeUnit::Minutes,
                        TimeUnit::Hours => protocol::TimeUnit::Hours,
                        TimeUnit::Days => protocol::TimeUnit::Days,
                        _ => return None,
                    };
                    Some(protocol::TimeUnitLimits { unit, min, max })
                })
                .collect(),
        },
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
        let options = ModuleOptions::new(
            vec![Setting::new("size", "Size", kind)],
            stored,
            &Allowance::default(),
        );

        assert_eq!(options.get("size").unwrap(), 5.into());
        assert!(options.set("size", 0.into()).is_err());
        assert!(options.set("size", 9.into()).unwrap());
        assert!(!options.set("size", 9.into()).unwrap());
        assert!(options.reset("size").unwrap());
        assert!(options.changed_values().is_empty());
        assert!(options.get("other").is_err());
    }
}
