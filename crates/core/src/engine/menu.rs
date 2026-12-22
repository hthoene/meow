//! What modules add to the context menu of a page.

/// What the user clicked in the page of a tab.
#[derive(Clone, Default, PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "addresses and selected text must not be printed"
)]
pub struct ClickTarget {
    pub link: Option<String>,
    /// The address of an image, sound or video.
    pub media: Option<String>,
    pub media_kind: Option<MediaKind>,
    pub selection: Option<String>,
    pub is_editable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    /// Sound or video.
    Player,
}

/// An entry with a text in the language of the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub title: String,
    pub is_enabled: bool,
    pub is_checked: bool,
    pub has_line_above: bool,
    pub action: MenuAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    Invoke(MenuChoice),
    Open(Vec<MenuEntry>),
}

/// The command behind an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuChoice {
    pub module: String,
    pub command: String,
    /// The value of an entry that the module added while it runs.
    pub argument: Option<String>,
}
