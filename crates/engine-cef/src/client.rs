//! What Meow answers when CEF asks about a browser.

use cef::{
    Browser, BrowserSettings, CefString, Client, CommandHandler, ContextMenuHandler, DialogHandler,
    DictionaryValue, DisplayHandler, DownloadHandler, DragHandler, DraggableRegion, FindHandler,
    FocusHandler, Frame, FrameHandler, ImplBrowser, ImplClient, ImplDragHandler,
    ImplLifeSpanHandler, ImplWindow, JsdialogHandler, KeyboardHandler, LifeSpanHandler,
    LoadHandler, PermissionHandler, PopupFeatures, ProcessId, ProcessMessage, RequestHandler,
    WindowInfo, WindowOpenDisposition, WrapClient, WrapDragHandler, WrapLifeSpanHandler, rc::Rc,
    wrap_client, wrap_drag_handler, wrap_life_span_handler,
};
use meow_core::{PagePlace, ProfileId, TabId, WindowId};

use crate::{
    background_page::Subject,
    bridge::{self, Received},
    canvas, chrome_windows,
    commands::{Commands, Keyboard},
    content_size,
    context_menu::ContextMenu,
    deliveries,
    dialogs::Dialogs,
    display::Display,
    document_view,
    downloads::DownloadEvents,
    find_bar::{Focus, Matches},
    first_paint,
    floating::Content,
    hang,
    hooks::Hooks,
    interface, manifest,
    navigation::{Load, Requests},
    page_scheme, page_use,
    passwords::ChosenFile,
    permissions::Permissions,
    popup, programs,
    quiet::Frames,
    state::{self, Job, Link, post},
    zoom,
};

/// What a browser is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Interface(WindowId),
    Tab(TabId),
    ExtensionPopup(WindowId),
    /// A page of the interface in a popup.
    Menu(WindowId),
    /// The panel of a module, which is a page in a popup.
    Panel(WindowId),
    /// A page of the interface that never gets the keyboard focus.
    Floating(WindowId, Content),
    /// The page of the interface that searches this tab.
    FindBar(TabId),
    /// A page of Chromium that never appears, for the call with this number.
    HiddenPage(u32),
    /// Tells what CEF does not and never appears.
    BackgroundPage(ProfileId, Subject),
    /// Chrome opened it in a window of its own.
    Chrome,
}

wrap_client! {
    pub(crate) struct MeowClient {
        role: Role,
        hooks: Hooks,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(LifeSpan::new(self.role, self.hooks.clone()))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(Display::new(self.role))
        }

        fn jsdialog_handler(&self) -> Option<JsdialogHandler> {
            Some(Dialogs::new(self.role))
        }

        fn dialog_handler(&self) -> Option<DialogHandler> {
            match self.role {
                Role::HiddenPage(call) => Some(ChosenFile::new(call)),
                _ => None,
            }
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(Load::new(self.role))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(Requests::new(self.role, self.hooks.clone()))
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            (self.role != Role::Chrome).then(|| Keyboard::new(self.role))
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            match self.role {
                Role::Tab(tab) => Some(ContextMenu::new(tab)),
                _ => None,
            }
        }

        fn frame_handler(&self) -> Option<FrameHandler> {
            match self.role {
                Role::Tab(tab) => Some(Frames::new(tab)),
                _ => None,
            }
        }

        fn focus_handler(&self) -> Option<FocusHandler> {
            matches!(self.role, Role::FindBar(_) | Role::Floating(..) | Role::Menu(_))
                .then(|| Focus::new(self.role))
        }

        fn find_handler(&self) -> Option<FindHandler> {
            match self.role {
                Role::Tab(tab) => Some(Matches::new(tab)),
                _ => None,
            }
        }

        fn command_handler(&self) -> Option<CommandHandler> {
            Some(Commands::new(self.role))
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(DownloadEvents::new(self.role))
        }

        /// All other pages belong to Meow or to windows of Chrome.
        fn permission_handler(&self) -> Option<PermissionHandler> {
            matches!(self.role, Role::Tab(_)).then(|| Permissions::new(self.role))
        }

        fn drag_handler(&self) -> Option<DragHandler> {
            match self.role {
                Role::Interface(window) => Some(Drag::new(window)),
                _ => None,
            }
        }

        fn on_process_message_received(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _source: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> i32 {
            if let Some(canvas) = canvas::received(frame.as_deref(), message.as_deref()) {
                if let Role::Tab(tab) = self.role {
                    state::with(|state| state.set_canvas(tab, canvas));
                }
                return 1;
            }
            if page_use::is_sent_form(message.as_deref()) {
                if let Role::Tab(tab) = self.role {
                    state::with(|state| state.form_sent(tab));
                }
                return 1;
            }
            if zoom::is_change(message.as_deref()) {
                if let Role::Tab(tab) = self.role {
                    state::with(|state| state.report_zoom(tab));
                }
                return 1;
            }
            if let Some(found) = manifest::received(frame.as_deref(), message.as_deref()) {
                if let Role::Tab(tab) = self.role {
                    state::with(|state| state.emit_for_tab(tab, found));
                }
                return 1;
            }
            if hang::is_answer(message.as_deref()) {
                if let Role::Tab(tab) = self.role {
                    state::with(|state| state.page_responds(tab));
                }
                return 1;
            }
            let tab = match self.role {
                Role::Tab(tab) => Some(tab),
                _ => None,
            };
            let is_error = state::with(|state| {
                state.receive_from_error_page(tab, message.as_deref())
            });
            if is_error == Some(true) {
                return 1;
            }
            if let Some(report) = document_view::received(message.as_deref()) {
                if let (Role::Tab(tab), Some(browser)) = (self.role, browser.as_deref()) {
                    state::with(|state| state.receive_from_view(tab, browser, &report));
                }
                return 1;
            }
            if let Some(number) = first_paint::answered(message.as_deref()) {
                if let Role::ExtensionPopup(id) | Role::Menu(id) | Role::Panel(id) = self.role {
                    post(Job::ShowPopup(id, number));
                }
                return 1;
            }
            if let Some(content) = content_size::measured(message.as_deref()) {
                if let Role::Menu(id) = self.role
                    && let Some(window) = state::with(|state| state.window(id)).flatten()
                {
                    popup::fit(&window, content);
                }
                return 1;
            }
            if let Some((question, is_used)) = page_use::received(message.as_deref()) {
                if let Some(frame) = frame {
                    state::with(|state| state.receive_answer(question, frame, is_used));
                }
                return 1;
            }
            let sender = browser.as_ref().map(|browser| browser.identifier());
            if let (Some(browser), Some(number)) =
                (sender, deliveries::confirmed(message.as_deref()))
            {
                state::with(|state| state.deliveries.borrow_mut().finish(browser, number));
                return 1;
            }
            let received = bridge::received(frame.as_deref(), message.as_deref());
            let handled = received.is_some();
            state::with(|state| match (received, browser) {
                (Some(Received::Interface(text)), Some(browser)) => {
                    state.receive_from_interface(self.role, browser, text);
                }
                (Some(Received::ModulePage { address, text }), _) => {
                    state.receive_from_module_page(self.role, address, text);
                }
                _ => {}
            });
            handled.into()
        }
    }
}

wrap_life_span_handler! {
    struct LifeSpan {
        role: Role,
        hooks: Hooks,
    }

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            popup_id: i32,
            target: Option<&CefString>,
            target_name: Option<&CefString>,
            disposition: WindowOpenDisposition,
            user_gesture: i32,
            _features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut i32>,
        ) -> i32 {
            let is_module_page = frame.as_deref().is_some_and(|frame| {
                interface::is_module_page(&page_scheme::main_frame_address(frame))
            });
            let address = target.map_or_default(CefString::to_string);
            if is_module_page && !interface::may_follow(&address, user_gesture != 0) {
                return 1;
            }
            let is_clicked = user_gesture != 0;
            if let Some(browser) = browser.as_deref()
                && programs::ask(self.role, browser, frame.as_deref(), &address, is_clicked)
            {
                return 1;
            }
            if let Some(browser) = browser.as_deref()
                && !is_clicked
            {
                let name = target_name.map_or_default(CefString::to_string);
                let blocks = state::with(|state| {
                    state.blocks_popup(self.role, browser, frame.as_deref(), &address, name)
                });
                if blocks == Some(true) {
                    return 1;
                }
            }
            let place = chrome_windows::place_of(disposition);
            // With a connection to the website, the page of a module could send it anything from then on.
            let is_connected = (!is_module_page || interface::is_own_address(&address))
                && place != PagePlace::PrivateWindow;
            let (Role::Tab(opener), true) = (self.role, is_connected) else {
                if self.role == Role::Chrome {
                    return 0;
                }
                if let Some(browser) = browser {
                    state::with(|state| {
                        state.request_page(self.role, browser, address, place);
                    });
                }
                return 1;
            };
            // The page keeps the connection to the window it opens, which many logins need.
            if let Some(client) = client {
                let link = Link::new(target, disposition, frame.as_deref());
                // In a window of its own, the page would lose the connection.
                let foreground = place != PagePlace::Tab { foreground: false };
                let id = state::with(|state| state.expect_tab(popup_id, opener, foreground, link));
                let Some(id) = id.flatten() else { return 1 };
                *client = Some(MeowClient::new(Role::Tab(id), self.hooks.clone()));
            }
            0
        }

        /// Otherwise they would use the client of the page, and take its place.
        fn on_before_dev_tools_popup(
            &self,
            _browser: Option<&mut Browser>,
            _window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _use_default_window: Option<&mut i32>,
        ) {
            if let Some(client) = client {
                *client = Some(MeowClient::new(Role::Chrome, Hooks::default()));
            }
        }

        fn on_before_popup_aborted(&self, _browser: Option<&mut Browser>, popup_id: i32) {
            state::with(|state| state.forget_expected_tab(popup_id));
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return };
            state::with(|state| state.browser_created(self.role, &self.hooks, browser));
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                state::with(|state| state.browser_closed(self.role, browser));
            }
        }
    }
}

wrap_drag_handler! {
    struct Drag {
        window: WindowId,
    }

    impl DragHandler {
        fn on_draggable_regions_changed(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            regions: Option<&[DraggableRegion]>,
        ) {
            let Some(window) = state::with(|state| state.window(self.window)).flatten() else {
                return;
            };
            if let Some(native) = window.native() {
                native.set_draggable_regions(regions);
            }
            #[cfg(target_os = "linux")]
            window.title_bar.keep(regions.unwrap_or_default());
        }
    }
}
