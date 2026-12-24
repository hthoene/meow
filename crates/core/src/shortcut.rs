//! Key combinations and what they do. [`table`] is the only place that knows those of the browser itself.

mod keymap;
mod table;

use std::fmt;

use meow_module_api::Shortcut;
use meow_ui_protocol::Platform;

pub(crate) use self::keymap::{ChangedShortcuts, Declared, Keymap};

/// A key that can be part of a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A letter or digit, in upper case.
    Character(char),
    /// Any other key, by its name in the interface for modules.
    Named(&'static str),
}

const FUNCTION_KEYS: [&str; 24] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15",
    "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
];
/// Keys with a name that type something.
const TYPING_KEYS: [&str; 6] = ["Comma", "Minus", "Period", "Plus", "Slash", "Space"];

impl Key {
    /// The key that modules know by this name.
    pub fn from_name(name: &str) -> Option<Self> {
        let mut named = Shortcut::KEYS.iter().chain(&FUNCTION_KEYS);
        if let Some(name) = named.find(|known| **known == name) {
            return Some(Self::Named(name));
        }
        let mut characters = name.chars();
        let character = characters.next()?;
        let is_single = characters.next().is_none();
        (is_single && character.is_ascii_alphanumeric()).then_some(Self::Character(character))
    }

    /// The function key with this number, counted from one.
    pub fn function(number: usize) -> Option<Self> {
        Some(Self::Named(FUNCTION_KEYS.get(number.checked_sub(1)?)?))
    }

    fn is_function(self) -> bool {
        matches!(self, Self::Named(name) if FUNCTION_KEYS.contains(&name))
    }

    fn types(self) -> bool {
        match self {
            Self::Character(_) => true,
            Self::Named(name) => TYPING_KEYS.contains(&name),
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Character(character) => write!(formatter, "{character}"),
            Self::Named(name) => formatter.write_str(name),
        }
    }
}

/// A pressed key together with the modifiers held down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a key of its own"
)]
pub struct KeyPress {
    pub key: Key,
    /// Ctrl, or Command on macOS.
    pub command: bool,
    /// Ctrl on macOS. Always false elsewhere.
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    /// The right Alt key where it types characters. `alt` is also true then.
    pub alt_graph: bool,
}

impl KeyPress {
    /// Reads a combination such as `Mod+Shift+T`.
    pub(crate) fn parse(text: &str, platform: Platform) -> Option<Self> {
        let (modifiers, key) = text.rsplit_once('+').unwrap_or(("", text));
        let mut press = Self {
            key: Key::from_name(key)?,
            command: false,
            control: false,
            shift: false,
            alt: false,
            alt_graph: false,
        };
        for modifier in modifiers.split('+').filter(|name| !name.is_empty()) {
            match modifier {
                "Ctrl" if platform == Platform::MacOs => press.control = true,
                "Mod" | "Ctrl" => press.command = true,
                "Alt" => press.alt = true,
                "Shift" => press.shift = true,
                _ => return None,
            }
        }
        Some(press.normal())
    }

    /// Many keyboards need Shift to type a plus.
    fn normal(mut self) -> Self {
        self.shift &= self.key != Key::Named("Plus");
        self
    }

    fn has_modifier(self) -> bool {
        self.command || self.control || self.alt
    }

    /// Whether someone moves on or confirms with it while they choose a shortcut.
    pub(crate) fn is_navigation(self) -> bool {
        let is_key = matches!(self.key, Key::Named("Tab" | "Enter" | "Escape"));
        is_key && !self.has_modifier()
    }
}

/// Writes what [`KeyPress::parse`] reads.
impl fmt::Display for KeyPress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let modifiers = [
            (self.command, "Mod+"),
            (self.control, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ];
        for (is_held, name) in modifiers {
            if is_held {
                formatter.write_str(name)?;
            }
        }
        self.key.fmt(formatter)
    }
}

/// Who gets a combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyUse {
    /// The page, and Chromium after it.
    Free,
    /// Meow, and pages never see it.
    Meow,
    /// Meow, unless the page does something with it.
    MeowAfterPage,
    /// Only the page. It is the usual shortcut for something that has another one now, which Chromium does
    /// not know.
    Page,
}

impl KeyUse {
    /// Without a profile that could have other shortcuts.
    pub fn usual(key: KeyPress, platform: Platform) -> Self {
        Keymap::new(platform, &ChangedShortcuts::default(), &[]).key_use(key)
    }
}
