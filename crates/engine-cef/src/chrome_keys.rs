//! Chrome's own key combinations while the interface has the focus.
//!
//! Chrome handles them in the window of a tab. The interface is a page in another window, which has none
//! of them, so they are passed on to the visible tab. Those of Meow itself come first, see `commands`.

use cef::{ImplBrowser, ImplBrowserHost, KeyEvent, WindowOpenDisposition};
use meow_core::WindowId;

use crate::{commands::VIEW_SOURCE, keys::Combination, state};

const NONE: Combination = Combination {
    code: 0,
    command: false,
    control: false,
    shift: false,
    alt: false,
};

const fn plain(code: i32) -> Combination {
    Combination { code, ..NONE }
}

const fn shift(code: i32) -> Combination {
    Combination {
        shift: true,
        ..plain(code)
    }
}

/// With Ctrl, or Command on macOS.
const fn command(code: i32) -> Combination {
    Combination {
        command: true,
        ..plain(code)
    }
}

const fn command_shift(code: i32) -> Combination {
    Combination {
        shift: true,
        ..command(code)
    }
}

const fn letter(letter: char) -> i32 {
    letter as i32
}

// From `cef_command_ids.h`, which the crate does not contain.
pub(crate) const FIND: i32 = 37000;
pub(crate) const FIND_NEXT: i32 = 37001;
pub(crate) const FIND_PREVIOUS: i32 = 37002;
const OPEN_FILE: i32 = 40000;
pub(crate) const PRINT: i32 = 35003;
const SAVE_PAGE: i32 = 35004;
const RELOAD_BYPASSING_CACHE: i32 = 33007;
const ZOOM_PLUS: i32 = 38001;
const ZOOM_MINUS: i32 = 38003;
const ZOOM_NORMAL: i32 = 38002;
pub(crate) const CLEAR_BROWSING_DATA: i32 = 40013;
pub(crate) const SHOW_HISTORY: i32 = 40010;
const DEV_TOOLS: i32 = 40004;
const DEV_TOOLS_CONSOLE: i32 = 40005;
const DEV_TOOLS_INSPECT: i32 = 40023;
pub(crate) const FULLSCREEN: i32 = 34030;
const DEV_TOOLS_TOGGLE: i32 = 40237;
const TASK_MANAGER: i32 = 40286;

const F3: i32 = 0x72;
const F5: i32 = 0x74;
const F11: i32 = 0x7A;
const F12: i32 = 0x7B;
const ESCAPE: i32 = 0x1B;
const DELETE: i32 = 0x2E;
const PLUS: [i32; 2] = [0xBB, 0x6B];
const MINUS: [i32; 2] = [0xBD, 0x6D];
const ZERO: [i32; 2] = [0x30, 0x60];

/// The same on every system.
const COMMON: [(Combination, i32); 15] = [
    (command(letter('F')), FIND),
    (command(letter('G')), FIND_NEXT),
    (command_shift(letter('G')), FIND_PREVIOUS),
    (command(letter('O')), OPEN_FILE),
    (command(letter('P')), PRINT),
    (command(letter('S')), SAVE_PAGE),
    (command_shift(letter('R')), RELOAD_BYPASSING_CACHE),
    (command(PLUS[0]), ZOOM_PLUS),
    (command_shift(PLUS[0]), ZOOM_PLUS),
    (command(PLUS[1]), ZOOM_PLUS),
    (command(MINUS[0]), ZOOM_MINUS),
    (command(MINUS[1]), ZOOM_MINUS),
    (command(ZERO[0]), ZOOM_NORMAL),
    (command(ZERO[1]), ZOOM_NORMAL),
    (command_shift(DELETE), CLEAR_BROWSING_DATA),
];

#[cfg(not(target_os = "macos"))]
const OWN: [(Combination, i32); 12] = [
    (command(letter('H')), SHOW_HISTORY),
    (command(letter('U')), VIEW_SOURCE),
    (command_shift(letter('I')), DEV_TOOLS),
    (command_shift(letter('J')), DEV_TOOLS_CONSOLE),
    (command_shift(letter('C')), DEV_TOOLS_INSPECT),
    (command(F5), RELOAD_BYPASSING_CACHE),
    (shift(F5), RELOAD_BYPASSING_CACHE),
    (plain(F3), FIND_NEXT),
    (shift(F3), FIND_PREVIOUS),
    (plain(F11), FULLSCREEN),
    (plain(F12), DEV_TOOLS_TOGGLE),
    (shift(ESCAPE), TASK_MANAGER),
];

#[cfg(target_os = "macos")]
const OWN: [(Combination, i32); 6] = [
    (command(letter('Y')), SHOW_HISTORY),
    (command_alt(letter('U')), VIEW_SOURCE),
    (command_alt(letter('I')), DEV_TOOLS),
    (command_alt(letter('J')), DEV_TOOLS_CONSOLE),
    (command_alt(letter('C')), DEV_TOOLS_INSPECT),
    (
        Combination {
            control: true,
            ..command(letter('F'))
        },
        FULLSCREEN,
    ),
];

#[cfg(target_os = "macos")]
const fn command_alt(code: i32) -> Combination {
    Combination {
        alt: true,
        ..command(code)
    }
}

fn command_for(pressed: Combination) -> Option<i32> {
    let mut all = COMMON.iter().chain(&OWN);
    let (_, command) = all.find(|(known, _)| *known == pressed)?;
    Some(*command)
}

/// Returns whether the key belongs to Chrome and there is a tab that can use it.
pub(crate) fn pass_on(window: WindowId, event: &KeyEvent) -> bool {
    let Some(command) = Combination::pressed(event).and_then(command_for) else {
        return false;
    };
    let host = state::with(|state| {
        let tab = state.window(window)?.active.get()?;
        state.tab_browser(tab)?.host()
    });
    let Some(host) = host.flatten() else {
        return false;
    };
    host.execute_chrome_command(command, WindowOpenDisposition::CURRENT_TAB);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_complete_combinations_are_passed_on() {
        assert_eq!(command_for(command(letter('F'))), Some(FIND));
        assert_eq!(command_for(command_shift(letter('G'))), Some(FIND_PREVIOUS));
        assert_eq!(command_for(plain(letter('F'))), None);
        assert_eq!(command_for(command(letter('A'))), None);
        // AltGr arrives as Ctrl+Alt and types characters.
        let typed = Combination {
            alt: true,
            ..command(letter('F'))
        };
        assert_eq!(command_for(typed), None);
    }
}
