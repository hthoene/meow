use std::fmt;

use serde::{Deserialize, Serialize};

/// A button of a module in the toolbar, as it looks for the visible tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ModuleButton {
    pub module: String,
    pub command: String,
    pub title: String,
    /// The name of an icon of the interface.
    pub icon: Option<String>,
    pub disabled: bool,
    /// Shown as switched on.
    pub checked: bool,
    pub badge: String,
}

/// Whether the user wants to see a button of a module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ModuleButtonChoice {
    pub command: String,
    pub title: String,
    pub shown: bool,
    pub default: bool,
}

/// The settings of a module, with texts in the language of the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ModuleSettings {
    pub id: String,
    pub name: String,
    pub description: String,
    pub area: SettingsArea,
    pub settings: Vec<ModuleSetting>,
    pub buttons: Vec<ModuleButtonChoice>,
}

/// Where the settings page shows the settings of a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum SettingsArea {
    /// In a category with the name of the module.
    Own,
    /// In the category for tabs.
    Tabs,
    /// Together with the add-on that it belongs to.
    AddOn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ModuleSetting {
    pub key: String,
    pub title: String,
    pub description: String,
    /// Settings with the same section stand together under it. Empty for none.
    pub section: String,
    /// Key of a switch of the same module. The setting is only visible while that one is on.
    pub needs: Option<String>,
    pub control: SettingControl,
    pub value: SettingValue,
    pub default: SettingValue,
}

/// What the user changes a setting with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SettingControl {
    Toggle,
    Integer {
        #[cfg_attr(test, ts(type = "number"))]
        min: i64,
        #[cfg_attr(test, ts(type = "number"))]
        max: i64,
    },
    Text,
    Choice {
        options: Vec<SettingOption>,
    },
    /// Several texts.
    List,
    /// A colour as `#rrggbb`.
    Color,
    /// A length of time as a number with its unit, such as `30m`.
    TimeSpan {
        units: Vec<TimeUnitLimits>,
    },
}

/// The numbers that a time span can have in one unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TimeUnitLimits {
    pub unit: TimeUnit,
    pub min: u32,
    pub max: u32,
}

/// Named like in the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum TimeUnit {
    #[serde(rename = "m")]
    Minutes,
    #[serde(rename = "h")]
    Hours,
    #[serde(rename = "d")]
    Days,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SettingOption {
    pub value: String,
    pub title: String,
}

/// The value of a setting. `Debug` hides it, because it can name websites of the user.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(untagged)]
pub enum SettingValue {
    Bool(bool),
    Integer(#[cfg_attr(test, ts(type = "number"))] i64),
    Text(String),
    List(Vec<String>),
}

impl fmt::Debug for SettingValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SettingValue(..)")
    }
}
