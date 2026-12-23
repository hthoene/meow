/// What the engine itself offers to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineTool {
    Print,
    /// Shows the page on the whole screen.
    FullScreen,
    History,
    Extensions,
    ClearBrowsingData,
}
