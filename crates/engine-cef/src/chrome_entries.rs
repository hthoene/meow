//! What Chrome puts into the context menu of pages. Most of what it adds beyond the usual leads to services
//! of Google or to parts of Chrome that Meow does not have, so only known entries stay.

use std::ops::RangeInclusive;

use cef::{ImplMenuModel, MenuItemType, MenuModel};

/// From `cef_command_ids.h`, which the crate does not contain.
const KEPT: [RangeInclusive<i32>; 27] = [
    // Back, forward, reload.
    33000..=33002,
    // View the source, print, save.
    35002..=35004,
    // Suggestions for a misspelled word, and the own dictionary.
    41000..=41005,
    41110..=41110,
    41112..=41112,
    // Writing direction.
    41122..=41123,
    57311..=57311,
    // Entries of the page itself, then those of extensions.
    47000..=48999,
    EXTENSIONS,
    // Open a link in a tab, a window or privately, save or copy it.
    50100..=50104,
    50107..=50107,
    // Save, copy or open an image, or load it at last.
    50120..=50123,
    50126..=50126,
    // The same for the picture of a video, videos and sounds, and picture in picture.
    50130..=50133,
    50136..=50137,
    // Loop and controls of a player, turn a document.
    50140..=50143,
    // Edit text, also as plain text, and copy a link to it.
    50150..=50160,
    // Inspect.
    50162..=50162,
    // Look up a word on macOS.
    50165..=50165,
    // Save a document.
    50170..=50170,
    // Leave the full screen.
    50177..=50177,
    // Reload a frame, view its source.
    50180..=50181,
    // Open an address in the text, search for it.
    50190..=50192,
    // Use a passkey from another device.
    50194..=50194,
    // The symbols of the system.
    50220..=50220,
    // Open an address with a website that the user chose.
    52000..=52199,
    // There are no suggestions for a word.
    57313..=57313,
];
const EXTENSIONS: RangeInclusive<i32> = 49000..=50099;

/// Removes everything else, together with lines and menus that have nothing left to hold.
pub(crate) fn tidy(model: &MenuModel) {
    for index in (0..model.count()).rev() {
        let id = model.command_id_at(index);
        let kind = model.type_at(index);
        let is_needed = if kind == MenuItemType::SEPARATOR || EXTENSIONS.contains(&id) {
            true
        } else if kind == MenuItemType::SUBMENU {
            model.sub_menu_at(index).is_some_and(|menu| {
                tidy(&menu);
                menu.count() > 0
            })
        } else {
            KEPT.iter().any(|kept| kept.contains(&id))
        };
        if !is_needed {
            model.remove_at(index);
        }
    }
    let lines: Vec<_> = (0..model.count())
        .map(|index| model.type_at(index) == MenuItemType::SEPARATOR)
        .collect();
    for index in needless_lines(&lines).into_iter().rev() {
        model.remove_at(index);
    }
}

/// Lines at the edges and next to each other. The value of each entry says whether it is a line.
fn needless_lines(entries: &[bool]) -> Vec<usize> {
    let is_line = |index: usize| entries.get(index).copied().unwrap_or(true);
    let lines = (0..entries.len()).filter(|index| is_line(*index));
    // The last one of a row stays, unless the menu ends there.
    let ends = entries.iter().rposition(|is_line| !is_line);
    let begins = entries.iter().position(|is_line| !is_line);
    lines
        .filter(|index| {
            is_line(index + 1)
                || begins.is_none_or(|begins| *index < begins)
                || ends.is_none_or(|ends| *index > ends)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_only_stay_between_entries() {
        let needless = |menu: &str| {
            let entries: Vec<_> = menu.chars().map(|entry| entry == '-').collect();
            needless_lines(&entries)
        };
        assert_eq!(needless("a-b-c"), Vec::<usize>::new());
        assert_eq!(needless("--a--b---c--"), [0, 1, 3, 6, 7, 10, 11]);
        assert_eq!(needless("--"), [0, 1]);
        assert!(needless("").is_empty());
    }
}
