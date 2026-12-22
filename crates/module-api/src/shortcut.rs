//! Keyboard shortcuts.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// A keyboard shortcut such as `Mod+Shift+B`.
///
/// `Mod` is Ctrl, and Cmd on macOS. The other modifiers are `Ctrl`, `Alt` and `Shift`. The key is a letter,
/// a digit, `F1` to `F24`, or one of the names in [`Shortcut::KEYS`]. Except for function keys, at least
/// one modifier other than `Shift` is needed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Shortcut {
    modifiers: u8,
    key: String,
}

const MODIFIERS: [&str; 4] = ["Mod", "Ctrl", "Alt", "Shift"];
const SHIFT: u8 = 1 << 3;

impl Shortcut {
    /// Names of keys that are neither a letter, a digit nor a function key.
    pub const KEYS: &'static [&'static str] = &[
        "Backspace",
        "Comma",
        "Delete",
        "Down",
        "End",
        "Enter",
        "Escape",
        "Home",
        "Insert",
        "Left",
        "Minus",
        "PageDown",
        "PageUp",
        "Period",
        "Plus",
        "Right",
        "Slash",
        "Space",
        "Tab",
        "Up",
    ];

    /// Whether the modifier with this name is part of the shortcut.
    pub fn has_modifier(&self, name: &str) -> bool {
        self.modifier_names().any(|own| own == name)
    }

    /// The key without modifiers.
    pub fn key(&self) -> &str {
        &self.key
    }

    fn modifier_names(&self) -> impl Iterator<Item = &'static str> {
        let modifiers = self.modifiers;
        (0..)
            .zip(MODIFIERS)
            .filter_map(move |(bit, name)| (modifiers & 1 << bit != 0).then_some(name))
    }
}

fn is_function_key(key: &str) -> bool {
    let number = key
        .strip_prefix('F')
        .filter(|digits| !digits.starts_with(['0', '+']));
    number
        .and_then(|digits| digits.parse::<u8>().ok())
        .is_some_and(|number| number <= 24)
}

fn is_key(key: &str) -> bool {
    let single = matches!(key.as_bytes(), [b'A'..=b'Z' | b'0'..=b'9']);
    single || is_function_key(key) || Shortcut::KEYS.contains(&key)
}

impl FromStr for Shortcut {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let invalid = || Error::invalid("a shortcut looks like `Mod+Shift+B`");
        let (names, key) = text.rsplit_once('+').unwrap_or(("", text));
        let mut modifiers = 0;
        for name in names.split('+').filter(|_| !names.is_empty()) {
            let bit = MODIFIERS
                .iter()
                .position(|known| *known == name)
                .ok_or_else(invalid)?;
            modifiers |= 1 << bit;
        }
        let only_shift = modifiers == 0 || modifiers == SHIFT;
        if !is_key(key) || (only_shift && !is_function_key(key)) {
            return Err(invalid());
        }
        Ok(Self {
            modifiers,
            key: key.to_owned(),
        })
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for name in self.modifier_names() {
            write!(formatter, "{name}+")?;
        }
        formatter.write_str(&self.key)
    }
}

impl TryFrom<String> for Shortcut {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        text.parse()
    }
}

impl From<Shortcut> for String {
    fn from(shortcut: Shortcut) -> Self {
        shortcut.to_string()
    }
}
