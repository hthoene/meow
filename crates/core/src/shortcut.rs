//! Key combinations that work everywhere in the window.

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
}

/// A pressed key together with the modifiers held down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub key: Key,
    /// Ctrl, or Command on macOS.
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shortcut {
    NewTab,
    NewWindow,
    CloseTab,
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
                Key::Character('W') => Some(Shortcut::CloseWindow),
                Key::Character('M') => Some(Shortcut::ProfileMenu),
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
        shift: false,
        alt: false,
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
