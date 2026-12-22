//! What Meow answers when CEF asks about a browser.

use cef::{
    Browser, BrowserSettings, CefString, Client, CommandHandler, DictionaryValue, DisplayHandler,
    DragHandler, DraggableRegion, Frame, ImplBrowser, ImplBrowserHost, ImplClient, ImplDragHandler,
    ImplLifeSpanHandler, ImplWindow, KeyboardHandler, LifeSpanHandler, LoadHandler, PopupFeatures,
    ProcessId, ProcessMessage, RequestHandler, WindowInfo, WindowOpenDisposition, WrapClient,
    WrapDragHandler, WrapLifeSpanHandler, rc::Rc, wrap_client, wrap_drag_handler,
    wrap_life_span_handler,
};
use meow_core::{EngineEvent, TabId};

use crate::{
    bridge,
    commands::{Commands, Keyboard},
    navigation::{Display, Load, Requests, is_foreground},
    popup, state,
};

/// What a browser is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Interface,
    Tab(TabId),
    ExtensionPopup,
    /// Chrome opened it in a window of its own.
    Chrome,
}

wrap_client! {
    pub(crate) struct MeowClient {
        role: Role,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(LifeSpan::new(self.role))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(Display::new(self.role))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(Load::new(self.role))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(Requests::new(self.role))
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            (self.role != Role::Chrome).then(Keyboard::new)
        }

        fn command_handler(&self) -> Option<CommandHandler> {
            Some(Commands::new())
        }

        fn drag_handler(&self) -> Option<DragHandler> {
            (self.role == Role::Interface).then(Drag::new)
        }

        fn on_process_message_received(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _source: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> i32 {
            let text = bridge::received(frame.as_deref(), message.as_deref());
            let handled = text.is_some();
            if let (Some(text), Some(browser)) = (text, browser) {
                state::with(|state| {
                    state.add_interface_page(browser);
                    state.emit(EngineEvent::InterfaceMessage(text));
                });
            }
            handled.into()
        }
    }
}

wrap_life_span_handler! {
    struct LifeSpan {
        role: Role,
    }

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            popup_id: i32,
            target: Option<&CefString>,
            _target_name: Option<&CefString>,
            disposition: WindowOpenDisposition,
            _user_gesture: i32,
            _features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut i32>,
        ) -> i32 {
            let foreground = is_foreground(disposition);
            let Role::Tab(opener) = self.role else {
                if self.role == Role::Chrome {
                    return 0;
                }
                let address = target.map_or_default(CefString::to_string);
                state::with(|state| {
                    state.emit(EngineEvent::TabRequested { address, foreground });
                });
                return 1;
            };
            // The page keeps the connection to the window it opens, which many logins need.
            if let Some(client) = client {
                let id = state::with(|state| state.expect_tab(popup_id, opener, foreground));
                *client = id.map(|id| MeowClient::new(Role::Tab(id)));
            }
            0
        }

        fn on_before_popup_aborted(&self, _browser: Option<&mut Browser>, popup_id: i32) {
            state::with(|state| state.forget_expected_tab(popup_id));
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return };
            state::with(|state| state.browser_created(self.role, browser));
            if let (Role::ExtensionPopup, Some(host)) = (self.role, browser.host()) {
                host.set_auto_resize_enabled(1, Some(&popup::MIN_SIZE), Some(&popup::MAX_SIZE));
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                state::with(|state| state.browser_closed(self.role, browser));
            }
        }
    }
}

wrap_drag_handler! {
    struct Drag;

    impl DragHandler {
        fn on_draggable_regions_changed(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            regions: Option<&[DraggableRegion]>,
        ) {
            if let Some(window) = state::with(|state| state.window()).flatten() {
                window.set_draggable_regions(regions);
            }
        }
    }
}
