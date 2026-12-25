//! Values the user can change.

use serde::{Deserialize, Serialize};

use crate::error::Result;
pub use crate::time_span::{TimeSpan, TimeUnit, units_between};

/// Value of a setting.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum SettingValue {
    /// On or off.
    Bool(bool),
    /// A whole number.
    Integer(i64),
    /// A number.
    Number(f64),
    /// Text, a colour such as `#1e90ff`, a time span such as `30m`, or the value of a choice.
    Text(String),
    /// Several texts.
    List(Vec<String>),
}

redacted_debug!(SettingValue);

impl SettingValue {
    /// The value if it is on or off.
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The value if it is a whole number.
    pub const fn as_integer(&self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(*value),
            _ => None,
        }
    }

    /// The value if it is a text.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(value) => Some(value),
            _ => None,
        }
    }

    /// The value if it is a time span.
    pub fn as_time_span(&self) -> Option<TimeSpan> {
        self.as_text()?.parse().ok()
    }
}

impl From<TimeSpan> for SettingValue {
    fn from(value: TimeSpan) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<bool> for SettingValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for SettingValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<f64> for SettingValue {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<&str> for SettingValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for SettingValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<Vec<String>> for SettingValue {
    fn from(value: Vec<String>) -> Self {
        Self::List(value)
    }
}

manifest_record! {
    /// One option of [`SettingKind::Choice`].
    pub struct SettingOption {
        /// Stored value.
        value: String,
        /// Label shown to the user.
        title: String,
        ;
    }
}

/// Type, default and limits of a setting. It decides which control Meow shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
#[non_exhaustive]
pub enum SettingKind {
    /// A switch.
    Toggle {
        /// Default value.
        default: bool,
    },
    /// A whole number between two limits.
    Integer {
        /// Default value.
        default: i64,
        /// Smallest value.
        min: i64,
        /// Largest value.
        max: i64,
    },
    /// One line of text.
    Text {
        /// Default value.
        default: String,
    },
    /// One of several options.
    Choice {
        /// Value of the default option.
        default: String,
        /// All options.
        options: Vec<SettingOption>,
    },
    /// Several texts, such as addresses the user excludes.
    List {
        /// Default value.
        default: Vec<String>,
    },
    /// A colour as `#rrggbb`.
    Color {
        /// Default value.
        default: String,
    },
    /// A length of time, for which the user also chooses the unit. The value is a text such as `30m`.
    TimeSpan {
        /// Default value.
        default: TimeSpan,
        /// Shortest time. Smaller units than the one here are not offered.
        min: TimeSpan,
        /// Longest time. Larger units than the one here are not offered.
        max: TimeSpan,
    },
}

impl SettingKind {
    /// The value before the user changes it.
    pub fn default_value(&self) -> SettingValue {
        match self {
            Self::Toggle { default } => SettingValue::Bool(*default),
            Self::Integer { default, .. } => SettingValue::Integer(*default),
            Self::Text { default } | Self::Choice { default, .. } | Self::Color { default } => {
                SettingValue::Text(default.clone())
            }
            Self::TimeSpan { default, .. } => (*default).into(),
            Self::List { default } => SettingValue::List(default.clone()),
        }
    }

    /// Whether `value` is acceptable for this setting.
    pub fn accepts(&self, value: &SettingValue) -> bool {
        match (self, value) {
            (Self::Toggle { .. }, SettingValue::Bool(_))
            | (Self::Text { .. }, SettingValue::Text(_))
            | (Self::List { .. }, SettingValue::List(_)) => true,
            (Self::Integer { min, max, .. }, SettingValue::Integer(value)) => {
                (min..=max).contains(&value)
            }
            (Self::Choice { options, .. }, SettingValue::Text(value)) => {
                options.iter().any(|option| option.value == *value)
            }
            (Self::Color { .. }, SettingValue::Text(value)) => is_color(value),
            (Self::TimeSpan { min, max, .. }, value) => value.as_time_span().is_some_and(|span| {
                units_between(*min, *max).any(|(unit, least, most)| {
                    unit == span.unit() && (least..=most).contains(&span.count())
                })
            }),
            _ => false,
        }
    }
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

/// The module's own settings, as declared in
/// [`Contributions::settings`](crate::contribute::Contributions::settings).
///
/// Changes by the user arrive as [`Event::SettingChanged`](crate::Event::SettingChanged).
pub trait Settings {
    /// Current value, or the default. A stored value the declaration no longer accepts counts as unset.
    fn get(&self, key: &str) -> Result<SettingValue>;

    /// Changes a value.
    fn set(&self, key: &str, value: SettingValue) -> Result<()>;

    /// Returns to the default.
    fn reset(&self, key: &str) -> Result<()>;
}
