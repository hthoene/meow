use cef::BrowserHost;

/// Nobody has found out yet how a window could stay out of sight here.
pub(crate) fn can_hide() -> bool {
    false
}

pub(crate) fn hide(_browser: &BrowserHost) -> bool {
    false
}
