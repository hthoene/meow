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
use meow_core::{EngineEvent, Key, KeyPress};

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
            let Some(key) = event.and_then(keys::pressed).filter(|key| key.is_shortcut()) else {
                return 0;
            };
            state::with(|state| state.emit(EngineEvent::Shortcut(key)));
            1
        }

        /// The page did not use the key.
        fn on_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _system_event: SystemEvent<'_>,
        ) -> i32 {
            let closes = self.role == Role::ExtensionPopup && event.is_some_and(keys::is_escape);
            if closes {
                post(Job::ClosePopup);
            }
            closes.into()
        }
    }
}

wrap_command_handler! {
    pub(crate) struct Commands;

    impl CommandHandler {
        /// Keeps Chrome from opening windows of its own.
        fn on_chrome_command(
            &self,
            _browser: Option<&mut Browser>,
            command: i32,
            _disposition: WindowOpenDisposition,
        ) -> i32 {
            if !matches!(command, NEW_WINDOW | NEW_INCOGNITO_WINDOW | NEW_TAB) {
                return 0;
            }
            let new_tab = KeyPress {
                key: Key::Character('T'),
                command: true,
                shift: false,
                alt: false,
            };
            state::with(|state| state.emit(EngineEvent::Shortcut(new_tab)));
            1
        }
    }
}
