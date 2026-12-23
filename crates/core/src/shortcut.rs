//! Key combinations that work everywhere in the window.

use meow_module_api as api;

/// A key that can be part of a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A letter or digit, in upper case.
    Character(char),
    Tab,
    Left,
    Right,
    PageUp,
    PageDown,
    F4,
    F5,
    F6,
    /// Any other key, by its name in the interface for modules.
    Other(&'static str),
}

/// The names in the interface for modules. The other function keys follow from their number.
const NAMES: [(&str, Key); 8] = [
    ("Tab", Key::Tab),
    ("Left", Key::Left),
    ("Right", Key::Right),
    ("PageUp", Key::PageUp),
    ("PageDown", Key::PageDown),
    ("F4", Key::F4),
    ("F5", Key::F5),
    ("F6", Key::F6),
];

const FUNCTION_KEYS: [&str; 24] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15",
    "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
];

impl Key {
    /// The key that modules know by this name.
    pub fn from_name(name: &str) -> Option<Self> {
        if let Some((_, key)) = NAMES.iter().find(|(known, _)| *known == name) {
            return Some(*key);
        }
        let mut others = api::Shortcut::KEYS.iter().chain(&FUNCTION_KEYS);
        if let Some(name) = others.find(|known| **known == name) {
            return Some(Self::Other(name));
        }
        let mut characters = name.chars();
        let character = characters.next()?;
        characters
            .next()
            .is_none()
            .then_some(Self::Character(character))
    }

    /// The function key with this number, counted from one.
    pub fn function(number: usize) -> Option<Self> {
        Self::from_name(FUNCTION_KEYS.get(number.checked_sub(1)?)?)
    }
}

// macOS hides the program with Command and H, and its keyboards have no other key to delete.
const HISTORY: char = if cfg!(target_os = "macos") { 'Y' } else { 'H' };
const DELETE: &str = if cfg!(target_os = "macos") {
    "Backspace"
} else {
    "Delete"
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shortcut {
    NewTab,
    NewWindow,
    PrivateWindow,
    CloseTab,
    ReopenTab,
    NextTab,
    PreviousTab,
    /// Counted from zero.
    TabAt(usize),
    LastTab,
    MoveTabForward,
    MoveTabBack,
    FocusAddressBar,
    Reload,
    Back,
    Forward,
    CloseWindow,
    ProfileMenu,
    DownloadMenu,
    SavePage,
    BookmarkBar,
    History,
    ClearBrowsingData,
}

impl KeyPress {
    /// Whether the browser uses this combination, so that pages never see it.
    pub fn is_shortcut(self) -> bool {
        self.shortcut().is_some()
    }

    pub(crate) fn shortcut(self) -> Option<Shortcut> {
        match (self.command, self.shift, self.alt) {
            (true, false, false) => self.command_shortcut(),
            (true, true, false) => match self.key {
                Key::Tab => Some(Shortcut::PreviousTab),
                Key::PageDown => Some(Shortcut::MoveTabForward),
                Key::PageUp => Some(Shortcut::MoveTabBack),
                Key::Character('N') => Some(Shortcut::PrivateWindow),
                Key::Character('T') => Some(Shortcut::ReopenTab),
                Key::Character('W') => Some(Shortcut::CloseWindow),
                Key::Character('M') => Some(Shortcut::ProfileMenu),
                Key::Character('B') => Some(Shortcut::BookmarkBar),
                Key::Other(DELETE) => Some(Shortcut::ClearBrowsingData),
                _ => None,
            },
            (false, false, true) => match self.key {
                Key::Left => Some(Shortcut::Back),
                Key::Right => Some(Shortcut::Forward),
                Key::Character('D') => Some(Shortcut::FocusAddressBar),
                _ => None,
            },
            (false, false, false) => match self.key {
                Key::F5 => Some(Shortcut::Reload),
                Key::F6 => Some(Shortcut::FocusAddressBar),
                _ => None,
            },
            _ => None,
        }
    }

    fn command_shortcut(self) -> Option<Shortcut> {
        Some(match self.key {
            Key::Character('T') => Shortcut::NewTab,
            Key::Character('N') => Shortcut::NewWindow,
            Key::Character('W') | Key::F4 => Shortcut::CloseTab,
            Key::Character('L') => Shortcut::FocusAddressBar,
            Key::Character('R') => Shortcut::Reload,
            Key::Character('D') => Shortcut::SavePage,
            Key::Character('J') => Shortcut::DownloadMenu,
            Key::Character(HISTORY) => Shortcut::History,
            Key::Character('9') => Shortcut::LastTab,
            Key::Character(digit @ '1'..='8') => {
                Shortcut::TabAt(usize::try_from(digit.to_digit(10)?).ok()? - 1)
            }
            Key::Tab | Key::PageDown => Shortcut::NextTab,
            Key::PageUp => Shortcut::PreviousTab,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: KeyPress = KeyPress {
        key: Key::F5,
        command: false,
        control: false,
        shift: false,
        alt: false,
        alt_graph: false,
    };

    #[test]
    fn digits_select_a_tab_and_nine_the_last() {
        let press = |digit| KeyPress {
            key: Key::Character(digit),
            command: true,
            ..PLAIN
        };
        assert_eq!(press('1').shortcut(), Some(Shortcut::TabAt(0)));
        assert_eq!(press('8').shortcut(), Some(Shortcut::TabAt(7)));
        assert_eq!(press('9').shortcut(), Some(Shortcut::LastTab));
        assert_eq!(press('0').shortcut(), None);
    }

    #[test]
    fn typing_is_no_shortcut() {
        let typed = KeyPress {
            key: Key::Character('T'),
            ..PLAIN
        };
        assert!(!typed.is_shortcut());
        // AltGr arrives as Ctrl+Alt and types characters on many keyboards.
        let alt_gr = KeyPress {
            command: true,
            alt: true,
            ..typed
        };
        assert!(!alt_gr.is_shortcut());
    }
}
