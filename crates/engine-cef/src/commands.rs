//! Keys and Chrome's own commands that Meow handles itself.

#[cfg(target_os = "windows")]
use cef::sys::MSG;
#[cfg(target_os = "linux")]
use cef::sys::XEvent;
use cef::{
    Browser, BrowserHost, CommandHandler, ImplBrowser, ImplBrowserHost, ImplCommandHandler,
    ImplKeyboardHandler, KeyEvent, KeyboardHandler, WindowOpenDisposition, WrapCommandHandler,
    WrapKeyboardHandler, rc::Rc, wrap_command_handler, wrap_keyboard_handler,
};
use meow_core::{FindStep, KeyPress, PagePlace, TabEvent, WindowEvent};

use crate::{
    chrome_keys::{self, FIND, FIND_NEXT, FIND_PREVIOUS},
    client::Role,
    keys, page_scheme,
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
pub(crate) const VIEW_SOURCE: i32 = 35002;
/// The help of Chrome is about Chrome. The first one belongs to F1.
const HELP: [i32; 2] = [40019, 40020];
/// Passwords, history, deleting data, settings and extensions, see `Profile::can_show`. The others save
/// or show bookmarks, which private windows do not have.
const ABOUT_STORED_DATA: [i32; 10] = [
    35041, 40010, 40013, 40015, 40022, 35000, 35001, 40009, 40011, 40274,
];

/// Whether the browser belongs to a complete Chrome window. The command exists only there.
pub(crate) fn has_tab_bar(host: &BrowserHost) -> bool {
    host.can_execute_chrome_command(SELECT_NEXT_TAB) != 0
}

/// Handles the press of a key that Meow uses itself. Returns whether it is one.
pub(crate) fn use_key(role: Role, event: &KeyEvent) -> bool {
    let Some(key) = keys::pressed(event) else {
        return false;
    };
    let is_used = state::with(|state| {
        let window = state.window_of_role(role);
        window.map_or(key.is_shortcut(), |window| state.uses_key(window.id, key))
    });
    if is_used != Some(true) {
        return false;
    }
    press(role, key);
    true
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
            event.is_some_and(|event| use_key(self.role, event)).into()
        }

        /// The page did not use the key.
        fn on_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _system_event: SystemEvent<'_>,
        ) -> i32 {
            if let Role::Interface(_) | Role::FindBar(_) = self.role {
                let window = state::with(|state| state.window_of_role(self.role)).flatten();
                let pressed = window.zip(event);
                return pressed
                    .is_some_and(|(window, event)| chrome_keys::pass_on(window.id, event))
                    .into();
            }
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
            if let (Role::Tab(tab), Some(step)) = (self.role, find_step(command)) {
                state::with(|state| state.emit_for_tab(tab, TabEvent::FindRequested(step)));
                return 1;
            }
            let new_tab = PagePlace::Tab { foreground: true };
            let (address, place) = match command {
                NEW_TAB => (Some(String::new()), new_tab),
                NEW_WINDOW => (Some(String::new()), PagePlace::Window),
                NEW_INCOGNITO_WINDOW => (Some(String::new()), PagePlace::PrivateWindow),
                VIEW_SOURCE => (browser.as_deref().and_then(source_of), new_tab),
                _ => return (HELP.contains(&command) || is_missing(self.role, command)).into(),
            };
            if let (Some(browser), Some(address)) = (browser, address) {
                state::with(|state| state.request_page(self.role, browser, address, place));
            }
            1
        }
    }
}

/// Chrome would open its own find bar.
fn find_step(command: i32) -> Option<FindStep> {
    match command {
        FIND => Some(FindStep::Stay),
        FIND_NEXT => Some(FindStep::Next),
        FIND_PREVIOUS => Some(FindStep::Previous),
        _ => None,
    }
}

fn is_missing(role: Role, command: i32) -> bool {
    let is_private = || {
        let window = state::with(|state| state.window_of_role(role)).flatten();
        window.is_some_and(|window| window.profile.folders.is_none())
    };
    ABOUT_STORED_DATA.contains(&command) && is_private()
}

/// Chrome would add the source to its own tab bar, which Meow does not show.
fn source_of(browser: &Browser) -> Option<String> {
    let address = page_scheme::main_frame_address(&browser.main_frame()?);
    source_address(&address)
}

/// None if there is nothing to see.
pub(crate) fn source_address(address: &str) -> Option<String> {
    let has_source = !address.is_empty() && !address.starts_with("about:");
    has_source.then(|| format!("view-source:{address}"))
}
