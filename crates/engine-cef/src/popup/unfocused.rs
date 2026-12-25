//! Lets a card appear while the user goes on typing somewhere else.

#[cfg_attr(target_os = "windows", path = "unfocused/windows.rs")]
#[cfg_attr(not(target_os = "windows"), path = "unfocused/elsewhere.rs")]
mod system;

pub(super) use system::{IS_CERTAIN, show};
