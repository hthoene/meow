//! Keys and Chrome's own commands that Meow handles itself.

#[cfg(target_os = "windows")]
use cef::sys::MSG;
#[cfg(target_os = "linux")]
use cef::sys::XEvent;
use cef::{
    Browser, BrowserHost, CommandHandler, ImplBrowserHost, ImplCommandHandler, ImplKeyboardHandler,
    KeyEvent, KeyboardHandler, WindowOpenDisposition, WrapCommandHandler, WrapKeyboardHandler,
    rc::Rc, wrap_command_handler, wrap_keyboard_handler,
};
use meow_core::{Key, KeyPress, WindowEvent};

use crate::{
    client::Role,
    keys,
    state::{self, Job, post},
};

/// The event of the operating system behind a key press.
#[cfg(not(target_os = "macos"))]
type SystemEvent<'a> = Option<&'a mut SystemEventData>;
#[cfg(target_os = "windows")]
type SystemEventData = MSG;
#[cfg(target_os = "linux")]
type SystemEventData = XEvent;
#[cfg(target_os = "macos")]
type SystemEvent<'a> = *mut u8;

// From `cef_command_ids.h`, which the crate does not contain.
const NEW_WINDOW: i32 = 34000;
const NEW_INCOGNITO_WINDOW: i32 = 34001;
const NEW_TAB: i32 = 34014;
const SELECT_NEXT_TAB: i32 = 34016;

/// Whether the browser belongs to a complete Chrome window. The command exists only there.
pub(crate) fn has_tab_bar(host: &BrowserHost) -> bool {
    host.can_execute_chrome_command(SELECT_NEXT_TAB) != 0
}

fn press(role: Role, key: KeyPress) {
    state::with(|state| {
        if let Some(window) = state.window_of_role(role) {
            state.emit_for_window(window.id, WindowEvent::Shortcut(key));
        }
    });
}

wrap_keyboard_handler! {
    pub(crate) struct Keyboard {
        role: Role,
    }

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _system_event: SystemEvent<'_>,
            _is_keyboard_shortcut: Option<&mut i32>,
        ) -> i32 {
            let Some(key) = event.and_then(keys::pressed) else {
                return 0;
            };
            let is_used = state::with(|state| {
                let window = state.window_of_role(self.role);
                window.map_or(key.is_shortcut(), |window| state.uses_key(window.id, key))
            });
            if is_used != Some(true) {
                return 0;
            }
            press(self.role, key);
            1
        }

        /// The page did not use the key.
        fn on_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _system_event: SystemEvent<'_>,
        ) -> i32 {
            let closes = event.is_some_and(keys::is_escape);
            let (Role::ExtensionPopup(popup) | Role::Menu(popup) | Role::Panel(popup)) = self.role
            else {
                return 0;
            };
            if closes {
                post(Job::ClosePopup(popup));
                return 1;
            }
            0
        }
    }
}

wrap_command_handler! {
    pub(crate) struct Commands {
        role: Role,
    }

    impl CommandHandler {
        /// Keeps Chrome from opening windows of its own.
        fn on_chrome_command(
            &self,
            browser: Option<&mut Browser>,
            command: i32,
            _disposition: WindowOpenDisposition,
        ) -> i32 {
            let key = match command {
                NEW_WINDOW => 'N',
                NEW_TAB | NEW_INCOGNITO_WINDOW => 'T',
                _ => return 0,
            };
            if self.role != Role::Chrome {
                press(self.role, KeyPress {
                    key: Key::Character(key),
                    command: true,
                    control: false,
                    shift: false,
                    alt: false,
                    alt_graph: false,
                });
            } else if let Some(browser) = browser {
                // The profile knows which window of Meow gets the tab.
                state::with(|state| state.request_tab(self.role, browser, String::new(), true));
            }
            1
        }
    }
}
