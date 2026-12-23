use std::fmt::Debug;

use meow_ui_protocol::DefaultBrowser;

/// Asks the system which browser opens links. All methods wait for the system, so they need a thread of
/// their own.
pub trait DefaultBrowserService: Debug + Sync {
    /// Tells the system that Meow is a browser, so that the user can choose it there. Changes no choice.
    fn offer(&self);
    fn status(&self) -> DefaultBrowser;
    /// Lets the user make Meow the default. Some systems ask them to confirm it, and this does not wait
    /// for the answer.
    fn choose(&self) -> DefaultBrowser;
}

#[cfg(test)]
/// The system asks for no confirmation.
#[derive(Debug)]
pub(crate) struct TestBrowser;

#[cfg(test)]
impl DefaultBrowserService for TestBrowser {
    fn offer(&self) {}
    fn status(&self) -> DefaultBrowser {
        DefaultBrowser::Another
    }
    fn choose(&self) -> DefaultBrowser {
        DefaultBrowser::Meow
    }
}
