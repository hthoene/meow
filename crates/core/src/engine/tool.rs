/// What the engine itself offers to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineTool {
    /// Looks for text on the page.
    Find,
    Print,
    /// Shows the page on the whole screen.
    FullScreen,
    History,
    Extensions,
    ClearBrowsingData,
}
