//! The image of a tab that follows the pointer outside of the tab bar.

use meow_core::{DragImage, Point, Rect};

use crate::{
    floating::{self, Content},
    window::BrowserWindow,
};

/// Beside the pointer, so that the tab bar below stays visible.
const OFFSET: Point = Point { x: 12.0, y: 16.0 };

pub(crate) fn control(window: &BrowserWindow, action: DragImage) {
    match action {
        DragImage::Prepare => floating::prepare(window, Content::DragImage),
        DragImage::Show {
            pointer,
            width,
            height,
        } => {
            let place = Rect {
                x: pointer.x + OFFSET.x,
                y: pointer.y + OFFSET.y,
                width,
                height,
            };
            floating::show(window, Content::DragImage, &place);
        }
        DragImage::Close => window.drag_image.close(),
    }
}
