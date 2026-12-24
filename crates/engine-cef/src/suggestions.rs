//! What the address bar suggests, in a window above the page. Its page is there from the first letter until some
//! time after the last one, so that the list appears at once.

use std::cell::Cell;

use meow_core::{Rect, SuggestionWindow};

use crate::{
    floating::{self, Content, Floating},
    state::{Job, post_delayed},
    window::BrowserWindow,
};

/// Between the address bar and the list.
const GAP: f64 = 4.0;
/// How long the page waits for the next letter before it frees its memory.
const PATIENCE_MILLISECONDS: i64 = 60_000;

/// The suggestions of a window of Meow.
#[derive(Default)]
pub(crate) struct Suggestions {
    pub(crate) floating: Floating,
    /// How often the list was needed.
    use_count: Cell<u32>,
}

pub(crate) fn control(window: &BrowserWindow, action: SuggestionWindow) {
    match action {
        SuggestionWindow::Prepare => {
            use_list(window);
            floating::prepare(window, Content::Suggestions);
            // Maybe nothing else follows.
            release_later(window);
        }
        SuggestionWindow::Show { place, height } => {
            use_list(window);
            let place = Rect {
                y: (place.y + place.height).round() + GAP,
                height,
                ..place
            };
            floating::show(window, Content::Suggestions, &place);
        }
        SuggestionWindow::Hide => {
            window.suggestions.floating.hide();
            release_later(window);
        }
    }
}

fn use_list(window: &BrowserWindow) {
    let use_count = &window.suggestions.use_count;
    use_count.set(use_count.get() + 1);
}

fn release_later(window: &BrowserWindow) {
    let job = Job::ReleaseSuggestions(window.id, window.suggestions.use_count.get());
    post_delayed(job, PATIENCE_MILLISECONDS);
}

/// Frees the memory unless the list was needed again since then.
pub(crate) fn release(window: &BrowserWindow, use_count: u32) {
    if window.suggestions.use_count.get() == use_count {
        window.suggestions.floating.close();
    }
}
