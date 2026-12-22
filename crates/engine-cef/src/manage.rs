//! Switches extensions on and off and removes them.
//!
//! CEF has no interface for that. Chromium offers it only to scripts on a few of its own pages, so
//! each change loads one of them in a window that never appears, makes a single call there and
//! closes the window again. Address and call are fixed, only the identifier of the extension is
//! filled in.

use std::rc::Rc;

use cef::{
    Browser, CefString, DevToolsMessageObserver, Frame, ImplBrowser, ImplBrowserHost,
    ImplDevToolsMessageObserver, ImplFrame, ImplPanel, ImplPanelDelegate, ImplViewDelegate,
    ImplWindow, ImplWindowDelegate, Rect, Registration, RuntimeStyle, View, Window, WindowDelegate,
    WrapDevToolsMessageObserver, WrapWindowDelegate, rc::Rc as _, window_create_top_level,
    wrap_dev_tools_message_observer, wrap_window_delegate,
};
use meow_core::{ExtensionId, ProfileEvent, ProfileId, WindowId};
use serde_json::{Value, json};
use tracing::error;

use crate::{
    client::Role,
    profile::Profile,
    state::{self, Job, State, post, post_delayed},
    tab,
    window::BrowserWindow,
};

/// The smallest file of the page that Chromium offers the interface to.
const PAGE: &str = "chrome://extensions/strings.m.js";
/// Where the page is laid out if nobody ever sees anything of it.
const HIDDEN: Rect = Rect {
    x: 0,
    y: 0,
    width: 640,
    height: 480,
};
const REQUEST_ID: i32 = 1;
const TIMEOUT_MILLISECONDS: i64 = 15_000;
/// How Chromium reports that the user did not confirm the removal.
const CANCELED: &str = "canceled by user";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Enable,
    Disable,
    /// Chromium asks the user in this window to confirm it.
    Remove {
        asks_in: WindowId,
    },
}

/// A change that is being made, or waits for an earlier one of the same extension.
pub(crate) struct Running {
    number: u32,
    profile: Rc<Profile>,
    extension: ExtensionId,
    change: Change,
    is_started: bool,
    window: Option<Window>,
    /// CEF reports to the observer as long as this exists.
    registration: Option<Registration>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Outcome {
    Done,
    Canceled,
    Failed,
}

/// Chromium builds the identifier from the letters a to p.
fn is_identifier(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| matches!(byte, b'a'..=b'p'))
}

fn call(extension: &ExtensionId, change: Change) -> String {
    let id = &extension.0;
    match change {
        Change::Enable => format!("chrome.management.setEnabled('{id}', true)"),
        Change::Disable => format!("chrome.management.setEnabled('{id}', false)"),
        Change::Remove { .. } => format!("chrome.management.uninstall('{id}')"),
    }
}

fn outcome(succeeded: bool, answer: &Value) -> Outcome {
    let Some(exception) = answer.get("exceptionDetails") else {
        return if succeeded {
            Outcome::Done
        } else {
            Outcome::Failed
        };
    };
    let message = exception.pointer("/exception/description");
    let message = message.and_then(Value::as_str).unwrap_or_default();
    if message.contains(CANCELED) {
        Outcome::Canceled
    } else {
        error!(cause = message, "Chromium did not change an extension");
        Outcome::Failed
    }
}

impl State {
    pub(crate) fn change_extension(
        &self,
        profile: ProfileId,
        extension: &ExtensionId,
        change: Change,
    ) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        if !is_identifier(&extension.0) {
            error!("an extension without a valid identifier cannot be changed");
            let event = ProfileEvent::ExtensionChangeFailed(extension.clone());
            self.emit_for_profile(profile.id, event);
            return;
        }
        let number = self.last_change.get() + 1;
        self.last_change.set(number);
        self.changes.borrow_mut().push(Running {
            number,
            profile: Rc::clone(&profile),
            extension: extension.clone(),
            change,
            is_started: false,
            window: None,
            registration: None,
        });
        self.start_next_change(&profile, extension);
    }

    /// Loads the page for the oldest change of an extension, so that the newest one wins.
    fn start_next_change(&self, profile: &Rc<Profile>, extension: &ExtensionId) {
        let next = {
            let mut changes = self.changes.borrow_mut();
            let next = changes
                .iter_mut()
                .find(|running| {
                    Rc::ptr_eq(&running.profile, profile) && running.extension == *extension
                })
                .filter(|running| !running.is_started);
            next.map(|running| {
                running.is_started = true;
                running.number
            })
        };
        let Some(number) = next else { return };
        post_delayed(Job::ExpireChange(number), TIMEOUT_MILLISECONDS);
        let role = Role::ExtensionChange(number);
        let view = tab::create_view(profile, role, PAGE, RuntimeStyle::CHROME);
        match view {
            Some(view) => {
                window_create_top_level(Some(&mut ChangeWindow::new(number, View::from(&view))));
            }
            None => self.finish_change(number, Outcome::Failed),
        }
    }

    /// The page is loaded.
    pub(crate) fn make_change(&self, number: u32, browser: &Browser, frame: &Frame) {
        let address = CefString::from(&frame.url()).to_string();
        let call = {
            let changes = self.changes.borrow();
            let running = changes.iter().find(|running| running.number == number);
            running
                .filter(|running| running.registration.is_none() && address == PAGE)
                .map(|running| call(&running.extension, running.change))
        };
        let (Some(call), Some(host)) = (call, browser.host()) else {
            return;
        };
        let registration = host.add_dev_tools_message_observer(Some(&mut Answer::new(number)));
        let mut changes = self.changes.borrow_mut();
        if let Some(running) = changes.iter_mut().find(|running| running.number == number) {
            running.registration = registration;
        }
        drop(changes);
        let request = json!({
            "id": REQUEST_ID,
            "method": "Runtime.evaluate",
            // Chromium accepts a removal only from the user, who just decided about it.
            "params": { "expression": call, "awaitPromise": true, "userGesture": true },
        });
        host.send_dev_tools_message(Some(request.to_string().as_bytes()));
    }

    /// Gives up on a change, unless it waits for the user.
    pub(crate) fn expire_change(&self, number: u32) {
        let waits_for_user = self.changes.borrow().iter().any(|running| {
            let is_asking =
                matches!(running.change, Change::Remove { .. }) && running.registration.is_some();
            running.number == number && is_asking
        });
        if !waits_for_user {
            self.finish_change(number, Outcome::Failed);
        }
    }

    pub(crate) fn finish_change(&self, number: u32, outcome: Outcome) {
        let finished = {
            let mut changes = self.changes.borrow_mut();
            let index = changes.iter().position(|running| running.number == number);
            index.map(|index| changes.remove(index))
        };
        let Some(finished) = finished else { return };
        if let Some(window) = finished.window {
            window.close();
        }
        if matches!(outcome, Outcome::Failed) {
            error!(change = ?finished.change, "an extension could not be changed");
            let event = ProfileEvent::ExtensionChangeFailed(finished.extension.clone());
            self.emit_for_profile(finished.profile.id, event);
        }
        self.start_next_change(&finished.profile, &finished.extension);
    }

    /// The window closes in which Chromium asks the user.
    pub(crate) fn cancel_questions(&self, window: WindowId) {
        let questions: Vec<_> = {
            let changes = self.changes.borrow();
            let own = changes
                .iter()
                .filter(|running| running.change == Change::Remove { asks_in: window });
            own.map(|running| running.number).collect()
        };
        for number in questions {
            self.finish_change(number, Outcome::Canceled);
        }
    }

    /// The profile closes, so nobody waits for the result any more.
    pub(crate) fn abandon_changes(&self, profile: &Rc<Profile>) {
        let is_own = |running: &mut Running| Rc::ptr_eq(&running.profile, profile);
        let changes: Vec<_> = self.changes.borrow_mut().extract_if(.., is_own).collect();
        for window in changes.into_iter().filter_map(|running| running.window) {
            window.close();
        }
    }

    /// The window in which Chromium asks about a change.
    fn asks_in(&self, number: u32) -> Option<Rc<BrowserWindow>> {
        let changes = self.changes.borrow();
        let running = changes.iter().find(|running| running.number == number)?;
        match running.change {
            Change::Remove { asks_in } => self.window(asks_in),
            Change::Enable | Change::Disable => None,
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Answer {
        number: u32,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            id: i32,
            succeeded: i32,
            answer: Option<&[u8]>,
        ) {
            if id != REQUEST_ID {
                return;
            }
            let answer = answer.and_then(|answer| serde_json::from_slice(answer).ok());
            let outcome = outcome(succeeded != 0, &answer.unwrap_or_default());
            // The observer must not go away while it is called.
            post(Job::FinishChange(self.number, outcome));
        }
    }
}

wrap_window_delegate! {
    struct ChangeWindow {
        number: u32,
        view: View,
    }

    impl ViewDelegate {}

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle {
            // CEF blocks the page in its own style.
            RuntimeStyle::CHROME
        }

        fn is_frameless(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn parent_window(
            &self,
            _window: Option<&mut Window>,
            _is_menu: Option<&mut i32>,
            _can_activate_menu: Option<&mut i32>,
        ) -> Option<Window> {
            state::with(|state| state.asks_in(self.number)?.native()).flatten()
        }

        /// Chromium shows its question about a removal in the middle of this area.
        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            let area = state::with(|state| Some(state.asks_in(self.number)?.page_area()));
            area.flatten().unwrap_or(HIDDEN)
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            state::with(|state| {
                let mut changes = state.changes.borrow_mut();
                let running = changes.iter_mut().find(|running| running.number == self.number);
                if let Some(running) = running {
                    running.window = Some(window.clone());
                }
            });
            window.set_to_fill_layout();
            window.add_child_view(Some(&mut self.view.clone()));
            // Hidden windows get no layout on their own, and Chromium's question needs it.
            window.layout();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_identifiers_of_chromium_reach_the_page() {
        assert!(is_identifier(&"abcdefghijklmnop".repeat(2)));
        for invalid in ["", "abc", "'); alert('", &"q".repeat(32), &"A".repeat(32)] {
            assert!(!is_identifier(invalid), "{invalid}");
        }
    }

    #[test]
    fn a_removal_that_the_user_canceled_is_no_failure() {
        let answer =
            |message: &str| json!({"exceptionDetails": {"exception": {"description": message}}});
        let canceled = answer("Error: Extension a uninstall canceled by user.");
        assert!(matches!(outcome(true, &canceled), Outcome::Canceled));
        let failed = answer("Error: Failed to find extension with id a.");
        assert!(matches!(outcome(true, &failed), Outcome::Failed));
        assert!(matches!(outcome(true, &json!({})), Outcome::Done));
        assert!(matches!(outcome(false, &json!({})), Outcome::Failed));
    }
}
