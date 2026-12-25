use cef::Window;

/// Whether the system never gives the focus to a window that refuses it.
pub(crate) const IS_CERTAIN: bool = false;
pub(crate) const DECISION_MILLISECONDS: i64 = 500;

/// Windows cannot refuse it here, so the card gives it back.
pub(crate) fn refuse_focus(_window: &Window, _refuses: bool) {}
