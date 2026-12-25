//! Calls interfaces that Chromium only offers to scripts on a few of its own pages.
//!
//! Each call loads one of them in a window that the user never sees, runs a single
//! script there and closes the window again. The scripts are fixed, only identifiers are filled in.

mod window;

use std::{path::PathBuf, rc::Rc};

use cef::{
    Browser, CefString, DevToolsMessageObserver, Frame, ImplBrowser, ImplBrowserHost,
    ImplDevToolsMessageObserver, ImplFrame, ImplWindow, Registration, RuntimeStyle, View, Window,
    WrapDevToolsMessageObserver, rc::Rc as _, window_create_top_level,
    wrap_dev_tools_message_observer,
};
use meow_core::{BrowsingData, ExtensionId, TabId, TimeSpan, WindowId};
use serde_json::{Value, json};
use tracing::error;

use self::window::HiddenWindow;
use crate::{
    browsing_data::{self, ForgottenPage},
    client::Role,
    manage::{self, Change},
    passwords,
    profile::Profile,
    second_storage, sleep,
    state::{Job, State, post, post_delayed},
    tab,
    window::BrowserWindow,
};

const REQUEST_ID: i32 = 1;
const TIMEOUT_MILLISECONDS: i64 = 15_000;
/// How Chromium reports that the user did not confirm the removal of an extension.
const CANCELED: &str = "canceled by user";

/// What a call is for.
#[derive(Clone)]
pub(crate) enum Purpose {
    ChangeExtension(ExtensionId, Change),
    Sleep(Vec<TabId>),
    ClearData {
        window: WindowId,
        span: TimeSpan,
        data: BrowsingData,
    },
    ForgetVisits(Vec<ForgottenPage>),
    ImportPasswords(PathBuf),
    AllowExtensions,
    OpenSecondWindow,
}

/// A call that is being made, or waits for an earlier one about the same.
pub(crate) struct Call {
    number: u32,
    profile: Rc<Profile>,
    purpose: Purpose,
    is_started: bool,
    window: Option<Window>,
    /// CEF reports to the observer as long as this exists.
    registration: Option<Registration>,
}

#[derive(Debug, Clone)]
pub(crate) enum Outcome {
    /// With the result of the script.
    Done(Value),
    Canceled,
    Failed,
}

impl Purpose {
    fn page(&self) -> &'static str {
        match self {
            Self::ChangeExtension(..) => manage::PAGE,
            Self::Sleep(_) => sleep::PAGE,
            Self::ClearData { .. } => browsing_data::PAGE,
            Self::ForgetVisits(_) => browsing_data::HISTORY_PAGE,
            Self::ImportPasswords(_) => passwords::PAGE,
            Self::AllowExtensions => second_storage::EXTENSIONS_PAGE,
            Self::OpenSecondWindow => second_storage::WINDOWS_PAGE,
        }
    }

    fn timeout_milliseconds(&self) -> i64 {
        match self {
            Self::ClearData { .. } => browsing_data::TIMEOUT_MILLISECONDS,
            Self::ImportPasswords(_) => passwords::TIMEOUT_MILLISECONDS,
            Self::ChangeExtension(..)
            | Self::Sleep(_)
            | Self::ForgetVisits(_)
            | Self::AllowExtensions
            | Self::OpenSecondWindow => TIMEOUT_MILLISECONDS,
        }
    }

    /// The window that the user gave the order in, if the one of the page belongs to it.
    fn window(&self) -> Option<WindowId> {
        match self {
            Self::ChangeExtension(_, Change::Remove { asks_in: window })
            | Self::ClearData { window, .. } => Some(*window),
            _ => None,
        }
    }

    /// Chromium ends if the page that cleared the history is hidden by then.
    fn needs_visible_page(&self) -> bool {
        matches!(self, Self::ClearData { .. })
    }

    fn asks_user(&self) -> bool {
        matches!(self, Self::ChangeExtension(_, Change::Remove { .. }))
    }

    fn is_about_the_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::ChangeExtension(one, _), Self::ChangeExtension(other, _)) => one == other,
            (Self::Sleep(_), Self::Sleep(_))
            | (Self::ClearData { .. }, Self::ClearData { .. })
            | (Self::ForgetVisits(_), Self::ForgetVisits(_))
            | (Self::ImportPasswords(_), Self::ImportPasswords(_))
            | (Self::AllowExtensions, Self::AllowExtensions)
            | (Self::OpenSecondWindow, Self::OpenSecondWindow) => true,
            _ => false,
        }
    }
}

impl Call {
    fn is_for(&self, profile: &Rc<Profile>, purpose: &Purpose) -> bool {
        Rc::ptr_eq(&self.profile, profile) && self.purpose.is_about_the_same(purpose)
    }
}

fn outcome(succeeded: bool, answer: &Value) -> Outcome {
    let Some(exception) = answer.get("exceptionDetails") else {
        return if succeeded {
            let result = answer.pointer("/result/value");
            Outcome::Done(result.cloned().unwrap_or_default())
        } else {
            Outcome::Failed
        };
    };
    let message = exception.pointer("/exception/description");
    let message = message.and_then(Value::as_str).unwrap_or_default();
    if message.contains(CANCELED) {
        Outcome::Canceled
    } else {
        error!(cause = message, "Chromium rejected a call from its page");
        Outcome::Failed
    }
}

impl State {
    pub(crate) fn call_from_page(&self, profile: &Rc<Profile>, purpose: &Purpose) {
        let number = self.last_call.get() + 1;
        self.last_call.set(number);
        self.calls.borrow_mut().push(Call {
            number,
            profile: Rc::clone(profile),
            purpose: purpose.clone(),
            is_started: false,
            window: None,
            registration: None,
        });
        self.start_next_call(profile, purpose);
    }

    /// Changes a call about the same whose script did not run yet. Returns whether there is one.
    pub(crate) fn extend_call(
        &self,
        profile: &Rc<Profile>,
        purpose: &Purpose,
        extend: impl FnOnce(&mut Purpose),
    ) -> bool {
        let mut calls = self.calls.borrow_mut();
        let mut open = calls.iter_mut().filter(|call| call.registration.is_none());
        let call = open.find(|call| call.is_for(profile, purpose));
        call.map(|call| extend(&mut call.purpose)).is_some()
    }

    /// Loads the page for the oldest call about the same, so that the newest one wins.
    fn start_next_call(&self, profile: &Rc<Profile>, purpose: &Purpose) {
        let next = {
            let mut calls = self.calls.borrow_mut();
            let next = calls.iter_mut().find(|call| call.is_for(profile, purpose));
            next.filter(|call| !call.is_started).map(|call| {
                call.is_started = true;
                call.number
            })
        };
        let Some(number) = next else { return };
        post_delayed(Job::ExpireCall(number), purpose.timeout_milliseconds());
        let role = Role::HiddenPage(number);
        let view = tab::create_view(profile, role, purpose.page(), RuntimeStyle::CHROME);
        match view {
            Some(view) => {
                let is_shown = purpose.needs_visible_page();
                let mut window = HiddenWindow::new(number, View::from(&view), is_shown);
                window_create_top_level(Some(&mut window));
            }
            None => self.finish_call(number, &Outcome::Failed),
        }
    }

    /// The page is loaded.
    pub(crate) fn run_call(&self, number: u32, browser: &Browser, frame: &Frame) {
        let address = CefString::from(&frame.url()).to_string();
        let purpose = {
            let calls = self.calls.borrow();
            let call = calls.iter().find(|call| call.number == number);
            call.filter(|call| call.registration.is_none() && address == call.purpose.page())
                .map(|call| call.purpose.clone())
        };
        let (Some(purpose), Some(host)) = (purpose, browser.host()) else {
            return;
        };
        let script = match &purpose {
            Purpose::ChangeExtension(extension, change) => manage::script(extension, *change),
            Purpose::Sleep(tabs) => self.sleep_script(tabs),
            Purpose::ClearData { span, data, .. } => browsing_data::clear_script(*span, *data),
            Purpose::ForgetVisits(pages) => browsing_data::forget_script(pages),
            Purpose::ImportPasswords(_) => passwords::SCRIPT.to_owned(),
            Purpose::AllowExtensions => second_storage::ALLOW_EXTENSIONS.to_owned(),
            Purpose::OpenSecondWindow => second_storage::OPEN_WINDOW.to_owned(),
        };
        let registration = host.add_dev_tools_message_observer(Some(&mut Answer::new(number)));
        let mut calls = self.calls.borrow_mut();
        if let Some(call) = calls.iter_mut().find(|call| call.number == number) {
            call.registration = registration;
        }
        drop(calls);
        let request = json!({
            "id": REQUEST_ID,
            "method": "Runtime.evaluate",
            "params": {
                "expression": script,
                "awaitPromise": true,
                "returnByValue": true,
                // Chromium only removes an extension for the user, who just decided about it.
                "userGesture": true,
            },
        });
        host.send_dev_tools_message(Some(request.to_string().as_bytes()));
    }

    /// Gives up on a call, unless it waits for the user.
    pub(crate) fn expire_call(&self, number: u32) {
        let waits_for_user = self.calls.borrow().iter().any(|call| {
            let is_asking = call.purpose.asks_user() && call.registration.is_some();
            call.number == number && is_asking
        });
        if !waits_for_user {
            self.finish_call(number, &Outcome::Failed);
        }
    }

    pub(crate) fn finish_call(&self, number: u32, outcome: &Outcome) {
        let finished = {
            let mut calls = self.calls.borrow_mut();
            let index = calls.iter().position(|call| call.number == number);
            index.map(|index| calls.remove(index))
        };
        let Some(finished) = finished else { return };
        if let Some(window) = finished.window {
            window.close();
        }
        match &finished.purpose {
            Purpose::ChangeExtension(extension, change) => {
                self.report_change(&finished.profile, extension, *change, outcome);
            }
            Purpose::Sleep(tabs) => self.report_sleep(tabs, outcome),
            Purpose::ClearData { data, .. } => {
                browsing_data::report_cleared(&finished.profile, *data, outcome);
            }
            Purpose::ForgetVisits(_) => browsing_data::report_forgotten(&finished.profile, outcome),
            Purpose::ImportPasswords(_) => self.report_passwords(finished.profile.id, outcome),
            Purpose::AllowExtensions => self.report_allowed(&finished.profile, outcome),
            Purpose::OpenSecondWindow => self.report_second_window(&finished.profile, outcome),
        }
        self.start_next_call(&finished.profile, &finished.purpose);
    }

    /// The window closes that Chromium needs.
    pub(crate) fn cancel_calls(&self, window: WindowId) {
        let calls: Vec<_> = {
            let calls = self.calls.borrow();
            let own = calls
                .iter()
                .filter(|call| call.purpose.window() == Some(window));
            own.map(|call| call.number).collect()
        };
        for number in calls {
            self.finish_call(number, &Outcome::Canceled);
        }
    }

    /// The profile closes, so nobody waits for the results any more.
    pub(crate) fn abandon_calls(&self, profile: &Rc<Profile>) {
        let is_own = |call: &mut Call| Rc::ptr_eq(&call.profile, profile);
        let calls: Vec<_> = self.calls.borrow_mut().extract_if(.., is_own).collect();
        for window in calls.into_iter().filter_map(|call| call.window) {
            window.close();
        }
    }

    fn keep_window_of_call(&self, number: u32, window: &Window) {
        let mut calls = self.calls.borrow_mut();
        if let Some(call) = calls.iter_mut().find(|call| call.number == number) {
            call.window = Some(window.clone());
        }
    }

    pub(crate) fn purpose_of(&self, number: u32) -> Option<Purpose> {
        let calls = self.calls.borrow();
        let call = calls.iter().find(|call| call.number == number)?;
        Some(call.purpose.clone())
    }

    /// The window that the user gave the order in.
    fn owner_of_call(&self, number: u32) -> Option<Rc<BrowserWindow>> {
        let calls = self.calls.borrow();
        let call = calls.iter().find(|call| call.number == number)?;
        self.window(call.purpose.window()?)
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
            post(Job::FinishCall(self.number, outcome));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_removal_that_the_user_canceled_is_no_failure() {
        let answer =
            |message: &str| json!({"exceptionDetails": {"exception": {"description": message}}});
        let canceled = answer("Error: Extension a uninstall canceled by user.");
        assert!(matches!(outcome(true, &canceled), Outcome::Canceled));
        let failed = answer("Error: Failed to find extension with id a.");
        assert!(matches!(outcome(true, &failed), Outcome::Failed));
        assert!(matches!(outcome(true, &json!({})), Outcome::Done(_)));
        assert!(matches!(outcome(false, &json!({})), Outcome::Failed));
    }
}
