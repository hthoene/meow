use crate::{Point, TabId, WindowId};

/// Moves tabs with their pages to other windows. It belongs to an [`Engine`](crate::Engine).
pub trait TabMover {
    fn can_move_tabs(&self) -> bool;
    /// The other window belongs to the same profile. The tab is hidden until
    /// [`Engine::show_tab`](crate::Engine::show_tab).
    fn move_tab(&self, tab: TabId, window: WindowId);
    /// Finds out what is at a point, which is relative to `window`. The first one of `windows` is in front of
    /// the others.
    fn locate(&self, window: WindowId, point: Point, windows: &[WindowId]) -> PointerSpot;
    /// Controls the image of the tab that the user drags out of this window. It never gets the keyboard focus.
    fn control_drag_image(&self, window: WindowId, action: DragImage);
}

/// What is at the pointer while the user drags a tab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerSpot {
    /// Its position on the desktop, see [`Area`](crate::Area).
    pub desktop: (i32, i32),
    /// The window whose interface is there, and the position in it. None above a page.
    pub interface: Option<(WindowId, Point)>,
}

/// What happens to the image of a tab that follows the pointer. It is a page of the interface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragImage {
    /// Loads the page, so that it can appear.
    Prepare,
    /// Shows it at the pointer, or moves it there.
    Show {
        pointer: Point,
        width: f64,
        height: f64,
    },
    Close,
}
