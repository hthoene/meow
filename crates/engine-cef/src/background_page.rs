//! Pages of Chromium that never appear and tell what CEF does not.

use std::rc::Rc;

use cef::{
    Browser, BrowserView, DevToolsMessageObserver, ImplBrowser, ImplBrowserHost,
    ImplDevToolsMessageObserver, ImplPanel, ImplPanelDelegate, ImplViewDelegate, ImplWindow,
    ImplWindowDelegate, Rect, Registration, RuntimeStyle, View, Window, WindowDelegate,
    WrapDevToolsMessageObserver, WrapWindowDelegate, rc::Rc as _, window_create_top_level,
    wrap_dev_tools_message_observer, wrap_window_delegate,
};
use meow_core::ProfileId;
use serde_json::{Value, json};
use tracing::warn;

use crate::{
    client::Role,
    downloads,
    profile::Profile,
    sound,
    state::{self, Job, State, post},
    tab,
};

/// The function by which the scripts report something, as JSON.
const BINDING: &str = "meowReport";
/// Nobody ever sees it.
const HIDDEN: Rect = Rect {
    x: 0,
    y: 0,
    width: 320,
    height: 240,
};

/// What such a page tells about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Subject {
    Downloads,
    Sound,
}

impl Subject {
    const fn address(self) -> &'static str {
        match self {
            Self::Downloads => downloads::PAGE,
            Self::Sound => sound::PAGE,
        }
    }

    /// Runs once the page is loaded.
    const fn script(self) -> &'static str {
        match self {
            Self::Downloads => downloads::WATCH,
            Self::Sound => sound::WATCH,
        }
    }
}

pub(crate) struct Page {
    subject: Subject,
    window: Option<Window>,
    browser: Option<Browser>,
    /// CEF reports to the observer as long as this exists.
    registration: Option<Registration>,
}

/// Opens the page of a profile unless it is open.
pub(crate) fn open(profile: &Rc<Profile>, subject: Subject) {
    let pages = &profile.background_pages;
    if pages.borrow().iter().any(|page| page.subject == subject) {
        return;
    }
    let role = Role::BackgroundPage(profile.id, subject);
    let Some(view) = tab::create_view(profile, role, subject.address(), RuntimeStyle::CHROME)
    else {
        return;
    };
    pages.borrow_mut().push(Page {
        subject,
        window: None,
        browser: None,
        registration: None,
    });
    window_create_top_level(Some(&mut PageWindow::new(profile.id, subject, view)));
}

pub(crate) fn close(profile: &Profile, subject: Subject) {
    let page = {
        let mut pages = profile.background_pages.borrow_mut();
        let position = pages.iter().position(|page| page.subject == subject);
        position.map(|position| pages.remove(position))
    };
    if let Some(window) = page.and_then(|page| page.window) {
        window.close();
    }
}

pub(crate) fn close_all(profile: &Profile) {
    for subject in [Subject::Downloads, Subject::Sound] {
        close(profile, subject);
    }
}

/// None as long as the page loads.
pub(crate) fn browser(profile: &Profile, subject: Subject) -> Option<Browser> {
    let pages = profile.background_pages.borrow();
    let page = pages.iter().find(|page| page.subject == subject)?;
    page.browser.clone()
}

pub(crate) fn ask(browser: &Browser, method: &str, parameters: &Value) {
    if let Some(host) = browser.host() {
        // Nobody waits for the answers.
        let message = json!({ "id": 1, "method": method, "params": parameters });
        host.send_dev_tools_message(Some(message.to_string().as_bytes()));
    }
}

impl State {
    /// The page is loaded.
    pub(crate) fn run_background_page(
        &self,
        profile: ProfileId,
        subject: Subject,
        browser: &Browser,
    ) {
        let (Some(profile), Some(host)) = (self.profile(profile), browser.host()) else {
            return;
        };
        let mut observer = Reports::new(profile.id, subject);
        let registration = host.add_dev_tools_message_observer(Some(&mut observer));
        let mut pages = profile.background_pages.borrow_mut();
        if let Some(page) = pages.iter_mut().find(|page| page.subject == subject) {
            page.browser = Some(browser.clone());
            page.registration = registration;
        }
        drop(pages);
        let script = json!({ "expression": subject.script() });
        ask(browser, "Runtime.enable", &json!({}));
        ask(browser, "Runtime.addBinding", &json!({ "name": BINDING }));
        ask(browser, "Runtime.evaluate", &script);
    }

    pub(crate) fn receive_report(&self, profile: ProfileId, subject: Subject, report: &str) {
        let result = match subject {
            Subject::Downloads => {
                serde_json::from_str(report).map(|found| self.downloads_found(profile, found))
            }
            Subject::Sound => {
                serde_json::from_str(report).map(|sound| self.sound_changed(profile, &sound))
            }
        };
        if result.is_err() {
            warn!(?subject, "a page of Chromium reports something else");
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Reports {
        profile: ProfileId,
        subject: Subject,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_event(
            &self,
            _browser: Option<&mut Browser>,
            method: Option<&cef::CefString>,
            parameters: Option<&[u8]>,
        ) {
            if method.is_none_or(|method| method.to_string() != "Runtime.bindingCalled") {
                return;
            }
            let parameters: Option<Value> =
                parameters.and_then(|text| serde_json::from_slice(text).ok());
            let report = parameters.as_ref().and_then(|call| call["payload"].as_str());
            if let Some(report) = report {
                // The observer must not go away while it is called.
                post(Job::ReceiveReport(self.profile, self.subject, report.into()));
            }
        }
    }
}

wrap_window_delegate! {
    struct PageWindow {
        profile: ProfileId,
        subject: Subject,
        view: BrowserView,
    }

    impl ViewDelegate {}

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle {
            // CEF blocks these pages in its own style.
            RuntimeStyle::CHROME
        }

        fn is_frameless(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            HIDDEN
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            state::with(|state| {
                let profile = state.profile(self.profile)?;
                let mut pages = profile.background_pages.borrow_mut();
                let page = pages.iter_mut().find(|page| page.subject == self.subject);
                page?.window = Some(window.clone());
                Some(())
            });
            window.set_to_fill_layout();
            window.add_child_view(Some(&mut View::from(&self.view)));
        }
    }
}
