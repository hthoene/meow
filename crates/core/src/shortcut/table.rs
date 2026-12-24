//! The usual shortcuts of the browser.

use meow_ui_protocol::{BrowserAction as Action, Platform, ShortcutTopic as Topic};

/// Shortcuts that belong together, in the order of the settings.
pub(super) struct Group {
    pub(super) topic: Topic,
    pub(super) shortcuts: &'static [Usual],
}

/// What the browser does for a combination.
#[derive(Clone, Copy)]
pub(super) struct Usual {
    pub(super) action: Action,
    /// The first one is the best known.
    keys: &'static str,
    /// If macOS has others. Empty if it has none.
    mac_keys: Option<&'static str>,
}

impl Usual {
    pub(super) fn keys(&self, platform: Platform) -> impl Iterator<Item = &'static str> {
        let mac_keys = self.mac_keys.filter(|_| platform == Platform::MacOs);
        mac_keys.unwrap_or(self.keys).split_whitespace()
    }
}

const fn usual(action: Action, keys: &'static str) -> Usual {
    Usual {
        action,
        keys,
        mac_keys: None,
    }
}

const fn on_mac(mac_keys: &'static str, usual: Usual) -> Usual {
    Usual {
        mac_keys: Some(mac_keys),
        ..usual
    }
}

pub(super) static GROUPS: [Group; 4] = [
    Group {
        topic: Topic::Tabs,
        shortcuts: &[
            usual(Action::NewTab, "Mod+T"),
            usual(Action::CloseTab, "Mod+W Mod+F4"),
            usual(Action::ReopenTab, "Mod+Shift+T"),
            usual(Action::NextTab, "Ctrl+Tab Mod+PageDown"),
            usual(Action::PreviousTab, "Ctrl+Shift+Tab Mod+PageUp"),
            usual(Action::MoveTabForward, "Mod+Shift+PageDown"),
            usual(Action::MoveTabBack, "Mod+Shift+PageUp"),
            usual(Action::NewWindow, "Mod+N"),
            usual(Action::PrivateWindow, "Mod+Shift+N"),
            usual(Action::CloseWindow, "Mod+Shift+W"),
        ],
    },
    Group {
        topic: Topic::Page,
        shortcuts: &[
            // Option and D type a character on macOS.
            on_mac("Mod+L F6", usual(Action::AddressBar, "Mod+L Alt+D F6")),
            usual(Action::Back, "Alt+Left"),
            usual(Action::Forward, "Alt+Right"),
            usual(Action::Reload, "Mod+R F5"),
            usual(Action::ReloadCompletely, "Mod+Shift+R Mod+F5 Shift+F5"),
            usual(Action::FindOnPage, "Mod+F"),
            usual(Action::FindNext, "Mod+G F3"),
            usual(Action::FindPrevious, "Mod+Shift+G Shift+F3"),
            usual(Action::ZoomIn, "Mod+Plus"),
            usual(Action::ZoomOut, "Mod+Minus"),
            usual(Action::ResetZoom, "Mod+0"),
            on_mac("Mod+Ctrl+F", usual(Action::FullScreen, "F11")),
            usual(Action::Print, "Mod+P"),
            usual(Action::SavePage, "Mod+S"),
            usual(Action::OpenFile, "Mod+O"),
            on_mac("Mod+Alt+U", usual(Action::PageSource, "Mod+U")),
            on_mac(
                "Mod+Alt+I",
                usual(Action::DeveloperTools, "Mod+Shift+I F12"),
            ),
            on_mac("Mod+Alt+J", usual(Action::Console, "Mod+Shift+J")),
            on_mac("Mod+Alt+C", usual(Action::InspectElement, "Mod+Shift+C")),
        ],
    },
    Group {
        topic: Topic::Meow,
        shortcuts: &[
            // macOS hides the program with Command and H.
            on_mac("Mod+Y", usual(Action::History, "Mod+H")),
            usual(Action::Downloads, "Mod+J"),
            usual(Action::SaveBookmark, "Mod+D"),
            usual(Action::BookmarkBar, "Mod+Shift+B"),
            usual(Action::ProfileMenu, "Mod+Shift+M"),
            // Keyboards for macOS have no other key to delete.
            on_mac(
                "Mod+Shift+Backspace",
                usual(Action::ClearBrowsingData, "Mod+Shift+Delete"),
            ),
            on_mac("", usual(Action::TaskManager, "Shift+Escape")),
        ],
    },
    Group {
        topic: Topic::TabPositions,
        shortcuts: &[
            usual(Action::FirstTab, "Mod+1"),
            usual(Action::SecondTab, "Mod+2"),
            usual(Action::ThirdTab, "Mod+3"),
            usual(Action::FourthTab, "Mod+4"),
            usual(Action::FifthTab, "Mod+5"),
            usual(Action::SixthTab, "Mod+6"),
            usual(Action::SeventhTab, "Mod+7"),
            usual(Action::EighthTab, "Mod+8"),
            usual(Action::LastTab, "Mod+9"),
        ],
    },
];

/// What the system or a text field needs, apart from combinations that type a character.
pub(super) fn reserved(platform: Platform) -> impl Iterator<Item = &'static str> {
    const EVERYWHERE: &str = "
        Mod+A Mod+C Mod+V Mod+X Mod+Z Mod+Shift+V Mod+Shift+Z Mod+Enter Alt+Enter Mod+Space
        Mod+Left Mod+Right Mod+Up Mod+Down Mod+Shift+Left Mod+Shift+Right Mod+Shift+Up Mod+Shift+Down
        Mod+Home Mod+End Mod+Shift+Home Mod+Shift+End Mod+Backspace Alt+Backspace
    ";
    const ELSEWHERE: &str = "
        Mod+Y Mod+Delete Mod+Insert Alt+F4 Alt+Tab Alt+Shift+Tab Alt+Space Alt+Escape Mod+Escape
        Mod+Shift+Escape Mod+Alt+Delete Shift+F10
    ";
    const MAC: &str = "
        Mod+H Mod+M Mod+Q Mod+Tab Mod+Shift+Tab Mod+Comma Mod+Shift+3 Mod+Shift+4 Mod+Shift+5
        Mod+Alt+Escape Ctrl+Space Ctrl+Up Ctrl+Down Ctrl+Left Ctrl+Right
    ";
    let others = if platform == Platform::MacOs {
        MAC
    } else {
        ELSEWHERE
    };
    EVERYWHERE
        .split_whitespace()
        .chain(others.split_whitespace())
}

/// Whether pages may use the combination first, as in other browsers. The rest cannot be taken away
/// from the user.
pub(super) fn is_for_pages_first(action: Action) -> bool {
    matches!(
        action,
        Action::ReloadCompletely
            | Action::FindOnPage
            | Action::FindNext
            | Action::FindPrevious
            | Action::ZoomIn
            | Action::ZoomOut
            | Action::ResetZoom
            | Action::FullScreen
            | Action::Print
            | Action::SavePage
            | Action::OpenFile
            | Action::PageSource
            | Action::DeveloperTools
            | Action::Console
            | Action::InspectElement
            | Action::TaskManager
    )
}
