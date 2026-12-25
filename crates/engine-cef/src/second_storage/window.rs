//! Keeps the window of Chrome from ever appearing.
//!
//! CEF reports the window before Chrome shows it. It moves into another one that is never shown, so it cannot
//! appear either, and the system does not know it as a window of its own.

#[cfg_attr(target_os = "linux", path = "window/linux.rs")]
#[cfg_attr(target_os = "windows", path = "window/windows.rs")]
#[cfg_attr(target_os = "macos", path = "window/macos.rs")]
mod system;

pub(super) use self::system::{can_hide, hide};
