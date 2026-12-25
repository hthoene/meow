//! Follows the way of a tab from page to page.

use std::sync::Arc;

use cef::{
    AuthCallback, Browser, CefString, Errorcode, Frame, ImplBrowser, ImplFrame, ImplLoadHandler,
    ImplRequest, ImplRequestHandler, LoadHandler, Request, RequestHandler, ResourceRequestHandler,
    TerminationStatus, TransitionType, UnresponsiveProcessCallback, WindowOpenDisposition,
    WrapLoadHandler, WrapRequestHandler, rc::Rc, wrap_load_handler, wrap_request_handler,
};
use meow_core::{
    EngineEvent, NavigationStep, PagePlace, TabChange, TabEvent, TabId, host_of, is_third_party,
};
use meow_module_api::tabs::Transition;
use tracing::warn;

use crate::{
    canvas::Canvas,
    chrome_windows,
    client::Role,
    dialogs::SignIn,
    hooks::Hooks,
    interface, page_scheme, popup, programs,
    state::{self, Job, post},
    web_requests, xml_text,
};

pub(crate) fn report(tab: TabId, change: TabChange) {
    state::with(|state| state.emit_for_tab(tab, TabEvent::Changed(change)));
}

fn report_step(tab: TabId, step: NavigationStep) {
    state::with(|state| state.emit_for_tab(tab, TabEvent::Navigation(step)));
}

wrap_load_handler! {
    pub(crate) struct Load {
        role: Role,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: i32,
            can_go_back: i32,
            can_go_forward: i32,
        ) {
            if let Role::Tab(tab) = self.role {
                let change = TabChange::Loading {
                    loading: is_loading != 0,
                    can_go_back: can_go_back != 0,
                    can_go_forward: can_go_forward != 0,
                };
                report(tab, change);
                // Parts of the page can arrive without encryption until then.
                if is_loading == 0 {
                    state::with(|state| state.report_connection(tab));
                }
            }
        }

        fn on_load_start(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            transition: TransitionType,
        ) {
            let frame = frame.filter(|frame| frame.is_main() != 0);
            if let (Role::Tab(tab), Some(frame)) = (self.role, frame) {
                state::with(|state| {
                    state.end_quiet(tab);
                    state.page_replaced(tab);
                    state.replace_icon_page(tab);
                    state.page_responds(tab);
                    state.withdraw_media_prompts(tab);
                    state.dismiss_dialogs(tab);
                    state.forget_popups(tab);
                    state.with_tab(tab, |tab| tab.shown_by = None);
                });
                let address = CefString::from(&frame.url()).to_string();
                if interface::is_own_address(&address) {
                    // These pages do not report one, and must not start on that of the last website.
                    state::with(|state| state.set_canvas(tab, Canvas::Theme));
                }
                let transition = kind_of(transition);
                report_step(tab, NavigationStep::Committed { address, transition });
                // Every website has its own size.
                state::with(|state| {
                    state.report_zoom(tab);
                    state.report_connection(tab);
                });
            }
        }

        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            status: i32,
        ) {
            match (self.role, frame) {
                (Role::ExtensionPopup(window), Some(frame)) => {
                    popup::continue_loading(window, frame);
                }
                (Role::HiddenPage(number), Some(frame)) => {
                    if let Some(browser) = browser {
                        state::with(|state| state.run_call(number, browser, frame));
                    }
                }
                (Role::BackgroundPage(profile, subject), _) => {
                    if let Some(browser) = browser {
                        state::with(|state| state.run_background_page(profile, subject, browser));
                    }
                }
                (Role::Tab(tab), Some(frame)) if frame.is_main() != 0 => {
                    let is_own = interface::is_own_address(&CefString::from(&frame.url()).to_string());
                    // The status of Meow's own pages only keeps them out of the history.
                    let status = if is_own { 200 } else { status };
                    let status = u16::try_from(status).ok().filter(|status| *status > 0);
                    report_step(tab, NavigationStep::Finished { status });
                }
                _ => {}
            }
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            code: Errorcode,
            error: Option<&CefString>,
            address: Option<&CefString>,
        ) {
            let is_main = frame.is_some_and(|frame| frame.is_main() != 0);
            if let (Role::Tab(tab), true) = (self.role, is_main) {
                let address = address.map_or_default(CefString::to_string);
                let error = error.map_or_default(CefString::to_string);
                state::with(|state| state.dismiss_logins(tab));
                // The page stays if the attempt only ended, for example in a download. Otherwise an error
                // or a warning of Google takes its place, and CEF does not mention the new address.
                if code != Errorcode::ABORTED {
                    state::with(|state| state.expect_error(tab));
                    report(tab, TabChange::Address(address.clone()));
                    state::with(|state| state.fail_icon_page(tab, &address));
                }
                report_step(tab, NavigationStep::Failed { address, error });
            }
        }
    }
}

wrap_request_handler! {
    pub(crate) struct Requests {
        role: Role,
        hooks: Hooks,
    }

    impl RequestHandler {
        fn on_before_browse(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            user_gesture: i32,
            is_redirect: i32,
        ) -> i32 {
            let (Some(browser), Some(request)) = (browser, request) else {
                return 0;
            };
            let Some(frame) = frame else {
                return 0;
            };
            let is_main = frame.is_main() != 0;
            let address = CefString::from(&request.url()).to_string();
            // Everything else is a wish of the user or of Meow.
            let is_from_page = matches!(
                kind_of(request.transition_type()),
                Transition::Link | Transition::Form | Transition::Other
            );
            if is_main
                && is_from_page
                && interface::is_module_page(&CefString::from(&frame.url()).to_string())
                && !interface::may_follow(&address, user_gesture != 0)
            {
                return 1;
            }
            let is_clicked = user_gesture != 0;
            if programs::ask(self.role, browser, Some(frame), &address, is_clicked) {
                return 1;
            }
            if let (Role::Tab(tab), true) = (self.role, is_main) {
                let is_get = CefString::from(&request.method()).to_string() == "GET";
                let is_plain = is_get && kind_of(request.transition_type()) == Transition::Link;
                let is_link = is_plain && is_clicked && is_redirect == 0;
                if is_link && leaves_app(tab, frame, &address) {
                    let place = PagePlace::Tab { foreground: true };
                    state::with(|state| state.request_page(self.role, browser, address, place));
                    return 1;
                }
                state::with(|state| state.begin_first_page(tab, frame, is_plain));
            }
            if is_main {
                xml_text::note_source(&self.hooks, self.role, browser);
            }
            if let Role::Tab(tab) = self.role
                && is_dangerous(&self.hooks, tab, &address, is_main)
            {
                return 1;
            }
            if !is_main {
                return 0;
            }
            let cancel = match self.role {
                Role::Chrome if crate::try_accounts::is_on() => false,
                Role::Chrome => chrome_windows::take_over(browser, address),
                Role::Tab(tab) => {
                    let is_redirect = is_redirect != 0;
                    report_step(tab, NavigationStep::Started { address, is_redirect });
                    false
                }
                Role::Interface(_)
                | Role::ExtensionPopup(_)
                | Role::Menu(_)
                | Role::Panel(_)
                | Role::Floating(..)
                | Role::FindBar(_)
                | Role::HiddenPage(_)
                | Role::BackgroundPage(..) => false,
            };
            cancel.into()
        }

        fn resource_request_handler(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _is_navigation: i32,
            is_download: i32,
            initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            let (browser, frame) = (browser.as_deref(), frame.as_deref());
            let request = request?;
            let shows_page = matches!(self.role, Role::Tab(_)) && is_download == 0;
            web_requests::handler(&self.hooks, self.role, browser, frame, request, initiator, shows_page)
        }

        /// Runs on the IO thread.
        fn auth_credentials(
            &self,
            _browser: Option<&mut Browser>,
            origin_url: Option<&CefString>,
            is_proxy: i32,
            host: Option<&CefString>,
            port: i32,
            realm: Option<&CefString>,
            scheme: Option<&CefString>,
            callback: Option<&mut AuthCallback>,
        ) -> i32 {
            let (Role::Tab(tab), Some(callback)) = (self.role, callback) else {
                return 0;
            };
            let (server, area) = ((host, port), (realm, scheme));
            let sign_in = SignIn::new(origin_url, is_proxy != 0, server, area, callback);
            post(Job::AskToSignIn(tab, sign_in));
            1
        }

        /// Links opened with the middle mouse button, with Ctrl or from the context menu.
        fn on_open_urlfrom_tab(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            target: Option<&CefString>,
            disposition: WindowOpenDisposition,
            user_gesture: i32,
        ) -> i32 {
            if disposition == WindowOpenDisposition::CURRENT_TAB || self.role == Role::Chrome {
                return 0;
            }
            let address = target.map_or_default(CefString::to_string);
            let is_module_page = frame.as_deref().is_some_and(|frame| {
                interface::is_module_page(&page_scheme::main_frame_address(frame))
            });
            if is_module_page && !interface::may_follow(&address, user_gesture != 0) {
                return 1;
            }
            let frame = frame.as_deref();
            if let Some(browser) = browser
                && !programs::ask(self.role, browser, frame, &address, user_gesture != 0)
                && (user_gesture != 0 || !blocks_popup(self.role, browser, frame, &address))
            {
                let place = chrome_windows::place_of(disposition);
                state::with(|state| state.request_page(self.role, browser, address, place));
            }
            1
        }

        /// Otherwise Chrome would open a window about it.
        fn on_render_process_unresponsive(
            &self,
            _browser: Option<&mut Browser>,
            _callback: Option<&mut UnresponsiveProcessCallback>,
        ) -> i32 {
            let Role::Tab(tab) = self.role else { return 0 };
            state::with(|state| state.page_hangs(tab));
            1
        }

        fn on_render_process_responsive(&self, _browser: Option<&mut Browser>) {
            if let Role::Tab(tab) = self.role {
                state::with(|state| state.page_responds(tab));
            }
        }

        fn on_render_process_terminated(
            &self,
            browser: Option<&mut Browser>,
            status: TerminationStatus,
            code: i32,
            description: Option<&CefString>,
        ) {
            warn!(role = ?self.role, status = ?status.as_ref(), code, "a page crashed");
            if let Some(browser) = browser.map(|browser| browser.identifier()) {
                state::with(|state| state.deliveries.borrow_mut().forget(browser));
            }
            if let Role::Tab(tab) = self.role {
                let cause = description.map_or_default(CefString::to_string);
                state::with(|state| {
                    state.dismiss_dialogs(tab);
                    state.page_ended(tab);
                    state.page_crashed(tab, cause);
                });
            }
        }
    }
}

/// Whether a link leads from the website of an app to another one. That opens in a window with tabs.
/// Other pages, for example of a login, may lead on.
fn leaves_app(tab: TabId, frame: &Frame, address: &str) -> bool {
    let app = state::with(|state| Some(state.window_of(tab)?.app()?.address.clone()));
    let Some(app) = app.flatten() else {
        return false;
    };
    let page = CefString::from(&frame.url()).to_string();
    let is_foreign = |address: &str| is_third_party(host_of(address), host_of(&app));
    interface::is_website(address) && is_foreign(address) && !is_foreign(&page)
}

fn blocks_popup(role: Role, browser: &Browser, frame: Option<&Frame>, address: &str) -> bool {
    let blocks =
        state::with(|state| state.blocks_popup(role, browser, frame, address, String::new()));
    blocks == Some(true)
}

/// Whether the user has to be warned first. The core then shows a warning instead of a page in a tab.
fn is_dangerous(hooks: &Hooks, tab: TabId, address: &str, is_main: bool) -> bool {
    let Some(warning) = hooks.warning(address, is_main) else {
        return false;
    };
    if is_main {
        let address = address.to_owned();
        // The browser cannot load the warning while it still asks about the page.
        post(Job::Emit(Arc::new(move || EngineEvent::Tab {
            tab,
            event: TabEvent::PageBlocked {
                address: address.clone(),
                warning: warning.clone(),
            },
        })));
    }
    true
}

/// Why the page loads, as modules see it.
fn kind_of(transition: TransitionType) -> Transition {
    let value = *transition.as_ref() as u32;
    let has = |flag: TransitionType| value & *flag.as_ref() as u32 != 0;
    if has(TransitionType::FORWARD_BACK_FLAG) {
        return Transition::History;
    }
    let source = value & *TransitionType::SOURCE_MASK.as_ref() as u32;
    let is = |kind: TransitionType| source == *kind.as_ref() as u32;
    if is(TransitionType::RELOAD) {
        Transition::Reload
    } else if is(TransitionType::FORM_SUBMIT) {
        Transition::Form
    } else if is(TransitionType::EXPLICIT) {
        Transition::Typed
    } else if is(TransitionType::LINK) {
        Transition::Link
    } else {
        Transition::Other
    }
}
