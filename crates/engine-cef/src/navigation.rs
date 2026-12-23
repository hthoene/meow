//! Reports what pages do: address, title, icon and loading state.

use std::{mem::take, sync::Arc};

use cef::{
    Browser, CefString, CefStringList, DisplayHandler, Errorcode, Frame, ImplBrowser,
    ImplDisplayHandler, ImplFrame, ImplLoadHandler, ImplRequest, ImplRequestHandler, LoadHandler,
    Request, RequestHandler, ResourceRequestHandler, Size, TerminationStatus, TransitionType,
    WindowOpenDisposition, WrapDisplayHandler, WrapLoadHandler, WrapRequestHandler, rc::Rc,
    wrap_display_handler, wrap_load_handler, wrap_request_handler,
};
use meow_core::{EngineEvent, NavigationStep, TabChange, TabEvent, TabId};
use meow_module_api::tabs::Transition;
use tracing::warn;

use crate::{
    canvas::Canvas,
    chrome_windows, click,
    client::Role,
    hooks::Hooks,
    icon, interface, page_scheme, popup, programs,
    state::{self, Job, post},
    web_requests,
};

fn report(tab: TabId, change: TabChange) {
    state::with(|state| state.emit_for_tab(tab, TabEvent::Changed(change)));
}

fn report_step(tab: TabId, step: NavigationStep) {
    state::with(|state| state.emit_for_tab(tab, TabEvent::Navigation(step)));
}

wrap_display_handler! {
    pub(crate) struct Display {
        role: Role,
    }

    impl DisplayHandler {
        fn on_address_change(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            address: Option<&CefString>,
        ) {
            let (Some(browser), Some(address)) = (browser, address) else {
                return;
            };
            if frame.is_none_or(|frame| frame.is_main() == 0) {
                return;
            }
            let address = address.to_string();
            match self.role {
                Role::Tab(tab) => {
                    state::with(|state| state.leave_closed_tab(tab, &address));
                    report(tab, TabChange::Address(address));
                    state::with(|state| state.report_connection(tab));
                }
                Role::ExtensionPopup(window) if popup::is_missing(&address) => {
                    click::dispatch(window, browser);
                }
                Role::ExtensionPopup(_) if !popup::is_first_page(&address) => {
                    popup::follow_page_size(browser);
                }
                Role::Menu(window) | Role::Panel(window) => {
                    popup::follow_menu_size(window, browser);
                }
                Role::ExtensionPopup(_)
                | Role::HiddenPage(_)
                | Role::DownloadPage(_)
                | Role::Suggestions(_)
                | Role::FindBar(_)
                | Role::Interface(_)
                | Role::Chrome => {}
            }
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let (Role::Tab(tab), Some(title)) = (self.role, title) {
                state::with(|state| state.show_title(tab, title));
                report(tab, TabChange::Title(title.to_string()));
            }
        }

        fn on_favicon_urlchange(
            &self,
            browser: Option<&mut Browser>,
            addresses: Option<&mut CefStringList>,
        ) {
            let Role::Tab(tab) = self.role else { return };
            let best = addresses.and_then(|addresses| take(addresses).into_iter().next());
            match (best, browser) {
                (Some(address), Some(browser)) => icon::download(browser, tab, &address),
                _ => report(tab, TabChange::Icon(None)),
            }
        }

        fn on_auto_resize(&self, _browser: Option<&mut Browser>, size: Option<&Size>) -> i32 {
            let (Role::ExtensionPopup(id) | Role::Menu(id) | Role::Panel(id), Some(size)) =
                (self.role, size)
            else {
                return 0;
            };
            if let Some(window) = state::with(|state| state.window(id)).flatten() {
                popup::resize(&window, size);
                if self.role != Role::ExtensionPopup(id) {
                    popup::show_filled(&window, size);
                }
            }
            1
        }
    }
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
                    state.forget_popups(tab);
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
                (Role::DownloadPage(profile), _) => {
                    if let Some(browser) = browser {
                        state::with(|state| state.watch_downloads(profile, browser));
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
                // The page stays if the attempt only ended, for example in a download. Otherwise an error
                // or a warning of Google takes its place, and CEF does not mention the new address.
                if code != Errorcode::ABORTED {
                    report(tab, TabChange::Address(address.clone()));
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
                state::with(|state| state.begin_first_page(tab, frame, is_plain));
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
                | Role::Suggestions(_)
                | Role::FindBar(_)
                | Role::HiddenPage(_)
                | Role::DownloadPage(_) => false,
            };
            cancel.into()
        }

        fn resource_request_handler(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _is_navigation: i32,
            _is_download: i32,
            initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            let (browser, frame) = (browser.as_deref(), frame.as_deref());
            web_requests::handler(&self.hooks, self.role, browser, frame, request?, initiator)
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

        fn on_render_process_terminated(
            &self,
            browser: Option<&mut Browser>,
            status: TerminationStatus,
            code: i32,
            _description: Option<&CefString>,
        ) {
            warn!(role = ?self.role, status = ?status.as_ref(), code, "a page crashed");
            if let Some(browser) = browser.map(|browser| browser.identifier()) {
                state::with(|state| state.deliveries.borrow_mut().forget(browser));
            }
        }
    }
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
