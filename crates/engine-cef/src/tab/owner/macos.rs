use cef::Window;

/// The system knows the windows of the tabs as children, which CEF does not let anyone change.
pub(crate) const CAN_CHANGE: bool = false;
pub(crate) const IS_UNKNOWN_TO_CEF: bool = false;

pub(crate) fn change(_window: &Window, _owner: &Window) {}
