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
use meow_core::{FindStep, KeyPress, KeyUse, PagePlace, Storage, TabEvent, WindowEvent};

use crate::{
    client::Role,
    keys, page_scheme,
    state::{self, Job, post},
    tools::VIEW_SOURCE,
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
const FIND: i32 = 37000;
const FIND_NEXT: i32 = 37001;
const FIND_PREVIOUS: i32 = 37002;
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

/// Who gets the key, if the event is the press of one that shortcuts can use.
fn key_use(role: Role, event: &KeyEvent) -> Option<(KeyPress, KeyUse)> {
    let key = keys::pressed(event)?;
    let window = state::with(|state| state.window_of_role(role)).flatten()?;
    let key_use = state::with(|state| state.key_use(window.id, key))?;
    Some((key, key_use))
}

fn press(role: Role, key: KeyPress, event: &KeyEvent) {
    let is_repeated = keys::is_repeated(event);
    state::with(|state| {
        if let Some(window) = state.window_of_role(role) {
            state.emit_for_window(window.id, WindowEvent::Shortcut { key, is_repeated });
        }
    });
}

/// Handles the press of a key where no page can use it. Returns whether it is for Meow or for nobody.
pub(crate) fn use_key(role: Role, event: &KeyEvent) -> bool {
    match key_use(role, event) {
        Some((key, KeyUse::Meow | KeyUse::MeowAfterPage)) => press(role, key, event),
        Some((_, KeyUse::Page)) => {}
        Some((_, KeyUse::Free)) | None => return false,
    }
    true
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
            is_keyboard_shortcut: Option<&mut i32>,
        ) -> i32 {
            let Some(event) = event else { return 0 };
            match key_use(self.role, event) {
                Some((key, KeyUse::Meow)) => {
                    press(self.role, key, event);
                    1
                }
                Some((_, KeyUse::MeowAfterPage | KeyUse::Page)) => {
                    // Otherwise Chromium would use some of them before the page.
                    if let Some(is_keyboard_shortcut) = is_keyboard_shortcut {
                        *is_keyboard_shortcut = 1;
                    }
                    0
                }
                Some((_, KeyUse::Free)) | None => 0,
            }
        }

        /// The page did not use the key.
        fn on_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _system_event: SystemEvent<'_>,
        ) -> i32 {
            let Some(event) = event else { return 0 };
            let (Role::ExtensionPopup(popup) | Role::Menu(popup) | Role::Panel(popup)) = self.role
            else {
                return use_key(self.role, event).into();
            };
            if keys::is_escape(event) {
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
        let tab = match role {
            Role::Tab(tab) => state::with(|state| state.storage_of(tab)),
            _ => None,
        };
        let is_second = tab == Some(Storage::Accounts);
        window.is_some_and(|window| window.profile.folders.is_none() || is_second)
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
