//! Colours and other design tokens.

use crate::error::Result;

names! {
    /// Brightness of a theme.
    #[derive(Default)]
    pub enum ThemeMode {
        /// Dark text on light surfaces.
        Light = "light",
        /// Light text on dark surfaces.
        #[default]
        Dark = "dark",
        /// Light text on pure black.
        Black = "black",
    }
}

record! {
    /// A theme.
    pub struct Theme {
        /// Name, unique within the module that adds it. Listed themes of other origin have a prefix.
        id: String,
        /// Label shown to the user.
        title: String,
        ;
        /// Brightness.
        mode: ThemeMode,
        /// Design tokens by CSS variable without the leading dashes, such as `color-accent`. A token that is
        /// left out keeps the value of the built-in theme with the same mode.
        tokens: Vec<(String, String)>,
    }
}

/// Reads and changes the look of the browser. Needs [`Permission::Themes`](crate::Permission::Themes).
///
/// The module's own pages and panels follow the active theme without it, through the same CSS variables.
/// Changes arrive as [`Event::ThemeChanged`](crate::Event::ThemeChanged).
pub trait Themes {
    /// The active theme with all its tokens.
    fn current(&self) -> Result<Theme>;

    /// All themes the user can choose.
    fn list(&self) -> Result<Vec<Theme>>;

    /// Activates a listed theme.
    fn activate(&self, id: &str) -> Result<()>;

    /// Adds an own theme or replaces it.
    fn save(&self, theme: Theme) -> Result<()>;

    /// Removes an own theme. If it is active, the built-in theme with the same mode takes over.
    fn remove(&self, id: &str) -> Result<()>;
}
