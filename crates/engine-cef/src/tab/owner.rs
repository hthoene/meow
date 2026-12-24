//! Which window of Meow the window of a tab stays in front of.
//!
//! CEF only takes that once, when it creates the window of the tab. A tab that moves to another window of Meow
//! therefore changes it at the system. Its page does not notice, because it stays in its own window.

#[cfg_attr(target_os = "linux", path = "owner/linux.rs")]
#[cfg_attr(target_os = "windows", path = "owner/windows.rs")]
#[cfg_attr(target_os = "macos", path = "owner/macos.rs")]
mod system;

pub(crate) use self::system::{CAN_CHANGE, IS_UNKNOWN_TO_CEF, change};
