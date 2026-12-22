//! Small services: clipboard and timers.

use std::time::Duration;

use crate::error::Result;

/// Reads and replaces the clipboard's text.
///
/// Reading needs [`Permission::ClipboardRead`](crate::Permission::ClipboardRead), writing needs
/// [`Permission::ClipboardWrite`](crate::Permission::ClipboardWrite). Use it through
/// [`Context::read_clipboard`](crate::Context::read_clipboard) and
/// [`Context::write_clipboard`](crate::Context::write_clipboard).
pub trait Clipboard {
    /// The text on the clipboard, if there is any.
    fn read_text(&self) -> Result<Option<String>>;

    /// Replaces the clipboard's content.
    fn write_text(&self, text: &str) -> Result<()>;
}

/// Wakes the module up later. Needs no permission.
///
/// A timer fires as [`Event::TimerFired`](crate::Event::TimerFired). Timers end with the module. The browser
/// may delay them to let the processor sleep.
pub trait Timers {
    /// Starts a timer, replacing one with the same name. `repeat` keeps it firing at this interval.
    fn set(&self, name: &str, delay: Duration, repeat: bool) -> Result<()>;

    /// Stops a timer. Does nothing if there is none with this name.
    fn clear(&self, name: &str) -> Result<()>;
}
