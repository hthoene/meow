use serde::{Deserialize, Serialize};

/// A position inside the interface, in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The button that opens a menu or the popup of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    pub button: Rect,
    /// When the mouse went down on the button, in milliseconds since 1970. If that took the focus
    /// from what is open below the button, the click only closes it. `None` always opens it.
    pub pressed_at: Option<f64>,
}
