/// What the engine itself offers to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineTool {
    Print,
    /// Shows the page on the whole screen.
    FullScreen,
    Extensions,
    /// Loads the page again, also what the cache has.
    ReloadCompletely,
    /// Saves the page as a file.
    SavePage,
    /// Lets the user choose a file to show.
    OpenFile,
    PageSource,
    DeveloperTools,
    /// Where the developer tools show messages of the page.
    Console,
    /// Lets the user choose a part of the page for the developer tools.
    InspectElement,
    TaskManager,
}
