//! Reports what a page shows about itself: its address, title and icon, its size and whether it records.

use std::mem::take;

use cef::{
    Browser, CefString, CefStringList, DisplayHandler, Frame, ImplDisplayHandler, ImplFrame, Size,
    WrapDisplayHandler, rc::Rc, wrap_display_handler,
};
use meow_core::TabChange;

use crate::{click, client::Role, content_size, icon, navigation::report, popup, state};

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
            let Some(frame) = frame.filter(|frame| frame.is_main() != 0) else {
                return;
            };
            let address = address.to_string();
            match self.role {
                Role::Tab(tab) => {
                    state::with(|state| state.leave_closed_tab(tab, &address));
                    report(tab, TabChange::Address(address.clone()));
                    state::with(|state| {
                        state.restore_icon(tab, &address);
                        state.report_connection(tab);
                    });
                }
                Role::ExtensionPopup(window) if popup::is_missing(&address) => {
                    click::dispatch(window, browser);
                }
                Role::ExtensionPopup(_) if !popup::is_first_page(&address) => {
                    popup::follow_page_size(browser);
                }
                Role::Menu(_) => content_size::watch(frame),
                Role::Panel(window) => {
                    popup::follow_panel_size(window, browser);
                }
                Role::ExtensionPopup(_)
                | Role::HiddenPage(_)
                | Role::BackgroundPage(..)
                | Role::Floating(..)
                | Role::FindBar(_)
                | Role::Interface(_)
                | Role::Chrome => {}
            }
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let (Role::Tab(tab), Some(title)) = (self.role, title)
                && state::with(|state| state.has_new_error(tab)) != Some(true)
            {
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
            let Some(page) = state::with(|state| state.icon_page(tab)).flatten() else {
                return;
            };
            match (best, browser) {
                (Some(address), Some(browser)) => icon::download(browser, tab, page, &address),
                _ => {
                    state::with(|state| state.show_icon(tab, page, None));
                }
            }
        }

        fn on_auto_resize(&self, _browser: Option<&mut Browser>, size: Option<&Size>) -> i32 {
            let (Role::ExtensionPopup(id) | Role::Panel(id), Some(size)) =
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

        fn on_media_access_change(
            &self,
            _browser: Option<&mut Browser>,
            has_video: i32,
            has_audio: i32,
        ) {
            if let Role::Tab(tab) = self.role {
                let change = TabChange::Recording {
                    camera: has_video != 0,
                    microphone: has_audio != 0,
                };
                report(tab, change);
            }
        }
    }
}
