//! Pages whose process ended.
//!
//! Chromium puts a view of its own over them, which only disappears when something loads. So Meow loads the
//! page again and lets that fail at once, without asking the website. The error takes the same place in the
//! history, and `error_page` fills it.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use cef::{
    Browser, Callback, CefString, Errorcode, Frame, ImplBrowser, ImplBrowserHost, ImplFrame,
    ImplNavigationEntry, ImplRequest, ImplResourceHandler, ImplResourceRequestHandler,
    ImplResponse, Request, ResourceHandler, ResourceRequestHandler, ResourceType, Response,
    ReturnValue, WrapResourceHandler, WrapResourceRequestHandler, rc::Rc, wrap_resource_handler,
    wrap_resource_request_handler,
};
use meow_core::{PageProblem, TabId};

use crate::{
    client::Role,
    interface,
    state::{Job, State, post},
};

/// Tabs whose next page has to fail. Requests are answered on another thread.
static FAILING: Mutex<Vec<TabId>> = Mutex::new(Vec::new());
/// How long processes end after the user wanted that, including all pages that they show.
const ENDING: Duration = Duration::from_secs(3);

pub(crate) struct Crash {
    pub(crate) problem: PageProblem,
    pub(crate) code: String,
}

fn failing() -> MutexGuard<'static, Vec<TabId>> {
    FAILING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The next page of the tab may load.
pub(crate) fn finish(tab: TabId) {
    failing().retain(|known| *known != tab);
}

impl State {
    /// `code` is what the system calls the cause.
    pub(crate) fn page_crashed(&self, tab: TabId, code: String) {
        if failing().contains(&tab) {
            // Not even the error could be shown. The view of Chromium stays.
            finish(tab);
            return;
        }
        let ended = self.ended_page.get();
        let crash = if ended.is_some_and(|at| at.elapsed() < ENDING) {
            Crash {
                problem: PageProblem::Ended,
                code: String::new(),
            }
        } else {
            // Linux only has a number, which explains nothing.
            let is_name = code.parse::<i64>().is_err();
            Crash {
                problem: PageProblem::Crashed,
                code: if is_name { code } else { String::new() },
            }
        };
        self.with_tab(tab, |tab| tab.crash = Some(crash));
        // Chromium is still busy with the end of the process.
        post(Job::ReplaceCrashed(tab));
    }

    pub(crate) fn note_ended_page(&self) {
        self.ended_page.set(Some(Instant::now()));
    }

    pub(crate) fn replace_crashed(&self, tab: TabId) {
        let Some(browser) = self.tab_browser(tab) else {
            return;
        };
        let entry = browser
            .host()
            .and_then(|host| host.visible_navigation_entry());
        let Some(entry) = entry else { return };
        let address = CefString::from(&entry.url());
        if !can_fail(&address.to_string()) {
            return;
        }
        failing().push(tab);
        if entry.has_post_data() == 0 {
            // A service worker could answer otherwise.
            browser.reload_ignore_cache();
        } else if let Some(frame) = browser.main_frame() {
            // Chromium would ask whether to send the form again.
            frame.load_url(Some(&address));
        }
    }
}

/// CEF does not see the requests for pages of Chromium itself.
fn can_fail(address: &str) -> bool {
    interface::is_website(address)
        || interface::is_own_address(address)
        || address.starts_with("file://")
}

/// Lets the request for the page of a tab fail if its last one crashed.
pub(crate) fn handler(role: Role, request: &Request) -> Option<ResourceRequestHandler> {
    let Role::Tab(tab) = role else { return None };
    let is_failing =
        request.resource_type() == ResourceType::MAIN_FRAME && failing().contains(&tab);
    is_failing.then(Refusal::new)
}

wrap_resource_request_handler! {
    struct Refusal;

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            ReturnValue::CONTINUE
        }

        fn resource_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            Some(NoAnswer::new())
        }
    }
}

wrap_resource_handler! {
    struct NoAnswer;

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut i32>,
            _callback: Option<&mut Callback>,
        ) -> i32 {
            if let Some(handle_request) = handle_request {
                *handle_request = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            _response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            if let Some(response) = response {
                // Chromium does not try again by itself after this one.
                response.set_error(Errorcode::BLOCKED_BY_CLIENT);
            }
        }
    }
}
