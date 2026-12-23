//! Where a window is, so that it opens there again.

use serde::{Deserialize, Serialize};

/// A part of the desktop, which all screens share. A pixel is as large as a CSS pixel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// How much of the top of a window has to be on a screen, so that the user can move it.
const HANDLE: (i32, i32) = (120, 32);

impl Area {
    fn is_on(self, screen: Self) -> bool {
        self.overlap(screen) > 0
    }

    /// The size of what both have in common.
    fn overlap(self, other: Self) -> i64 {
        let common = |start: i32, length: i32, other_start: i32, other_length: i32| {
            let end = start
                .saturating_add(length)
                .min(other_start.saturating_add(other_length));
            i64::from(end.saturating_sub(start.max(other_start)).max(0))
        };
        common(self.x, self.width, other.x, other.width)
            * common(self.y, self.height, other.y, other.height)
    }

    /// The one that shows most of this, or the first one.
    fn screen(self, screens: &[Self]) -> Option<Self> {
        // The last one wins if several are equal.
        let screens = screens.iter().rev().copied();
        screens.max_by_key(|screen| self.overlap(*screen))
    }

    /// Moves this into a screen, and makes it smaller if it is too large.
    #[must_use]
    pub fn inside(self, screen: Self) -> Self {
        let width = self.width.min(screen.width);
        let height = self.height.min(screen.height);
        let within =
            |start: i32, first: i32, space: i32| start.min(first.saturating_add(space)).max(first);
        Self {
            x: within(self.x, screen.x, screen.width - width),
            y: within(self.y, screen.y, screen.height - height),
            width,
            height,
        }
    }

    /// The same place on another screen.
    #[must_use]
    fn carried(self, from: Self, to: Self) -> Self {
        Self {
            x: self.x.saturating_sub(from.x).saturating_add(to.x),
            y: self.y.saturating_sub(from.y).saturating_add(to.y),
            ..self
        }
    }
}

/// The place of a window, and the screens that belong to it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowPlace {
    /// Where the window is while it is not maximized.
    pub area: Area,
    pub maximized: bool,
    /// What windows can use of each screen. The main one comes first.
    pub screens: Vec<Area>,
}

impl WindowPlace {
    /// The place of a window that is maximized now and was in `area` before. The user may have moved it
    /// to another screen since.
    pub fn maximized(area: Area, now: Area, screens: Vec<Area>) -> Self {
        let screen = now.screen(&screens);
        let area = match (area.screen(&screens), screen) {
            (Some(before), Some(screen)) if before != screen => {
                area.carried(before, screen).inside(screen)
            }
            _ => area,
        };
        Self {
            area,
            maximized: true,
            screens,
        }
    }

    /// Where the window opens on the screens that there are now. It is exactly the old place if nothing
    /// about them has changed. Otherwise the window is completely on one of them.
    pub fn on(&self, screens: &[Area]) -> Area {
        let area = self.area;
        if self.screens == screens && screens.iter().any(|screen| self.can_be_moved_on(*screen)) {
            return area;
        }
        let Some(screen) = area.screen(screens) else {
            return area;
        };
        let before = area.screen(&self.screens);
        match before.filter(|_| !area.is_on(screen)) {
            Some(before) => area.carried(before, screen),
            None => area,
        }
        .inside(screen)
    }

    /// The screen on which the window opens, or `area` if there is none.
    pub fn screen_of(area: Area, screens: &[Area]) -> Area {
        area.screen(screens).unwrap_or(area)
    }

    fn can_be_moved_on(&self, screen: Area) -> bool {
        let (width, height) = HANDLE;
        let handle = Area {
            height,
            ..self.area
        };
        handle.overlap(screen) >= i64::from(width) * i64::from(height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn area(x: i32, y: i32, width: i32, height: i32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    const MAIN: Area = area(0, 0, 1920, 1040);
    const RIGHT: Area = area(1920, 0, 2560, 1400);

    fn place(area: Area) -> WindowPlace {
        WindowPlace {
            area,
            maximized: false,
            screens: vec![MAIN, RIGHT],
        }
    }

    #[test]
    fn a_window_returns_exactly_while_the_screens_stay_the_same() {
        for area in [area(100, 50, 900, 700), area(1500, 600, 900, 700)] {
            assert_eq!(place(area).on(&[MAIN, RIGHT]), area);
        }
    }

    #[test]
    fn a_window_of_a_missing_screen_keeps_its_place_on_another() {
        let window = place(area(2020, 80, 1200, 900));
        assert_eq!(window.on(&[MAIN]), area(100, 80, 1200, 900));
        let large = place(area(2200, 100, 2200, 1300));
        assert_eq!(large.on(&[MAIN]), MAIN);
    }

    #[test]
    fn a_window_fits_on_a_screen_that_became_smaller() {
        let window = place(area(1000, 500, 900, 500));
        let smaller = area(0, 0, 1280, 680);
        assert_eq!(window.on(&[smaller]), area(380, 180, 900, 500));
    }

    #[test]
    fn a_window_that_cannot_be_moved_returns_to_a_screen() {
        let window = place(area(5000, 3000, 900, 500));
        assert_eq!(window.on(&[MAIN, RIGHT]), area(1020, 540, 900, 500));
        let above = place(area(100, -400, 900, 500));
        assert_eq!(above.on(&[MAIN, RIGHT]), area(100, 0, 900, 500));
    }

    #[test]
    fn a_maximized_window_returns_to_the_screen_it_was_moved_to() {
        let before = area(100, 50, 900, 700);
        let screens = || vec![MAIN, RIGHT];
        let moved = WindowPlace::maximized(before, RIGHT, screens());
        assert_eq!(moved.area, area(2020, 50, 900, 700));
        assert_eq!(WindowPlace::maximized(before, MAIN, screens()).area, before);
    }
}
