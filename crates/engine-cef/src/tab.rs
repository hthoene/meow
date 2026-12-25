//! The window of a tab.

mod owner;
mod transfer;

use std::rc::Rc;

#[cfg(target_os = "linux")]
use cef::LinuxWindowProperties;
use cef::{
    Browser, BrowserSettings, BrowserView, BrowserViewDelegate, CefString, ChromeToolbarType,
    Client, ImplBrowser, ImplBrowserView, ImplBrowserViewDelegate, ImplFrame, ImplPanel,
    ImplPanelDelegate, ImplViewDelegate, ImplWindowDelegate, Rect, RequestContext, RuntimeStyle,
    Size, View, Window, WindowDelegate, WrapBrowserViewDelegate, WrapWindowDelegate,
    browser_view_create, rc::Rc as _, window_create_top_level, wrap_browser_view_delegate,
    wrap_window_delegate,
};
use meow_core::{ProfileEvent, Storage, TabEvent, TabId, WindowId};
use tracing::error;

use crate::{
    blocked_popups::BlockedPopups,
    canvas::{self, Canvas},
    client::{MeowClient, Role},
    crash::Crash,
    dialogs::Dialog,
    document_view::Access,
    find_bar::FindBar,
    hang::Pulse,
    page_icons::PageIcons,
    permissions::Prompt,
    profile::Profile,
    state::{self, Job, State, post},
    window::BrowserWindow,
};

/// How a tab goes that the user closed, unless its page asks them to stay and they do.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// Its browser closes.
    Close,
    /// It only has to leave its page.
    LeavePage,
    /// Its browser closes, but the user keeps it.
    Unload,
}

/// A tab in the engine. The window is missing while it is created.
pub(crate) struct Tab {
    pub(crate) id: TabId,
    pub(crate) owner: Rc<BrowserWindow>,
    pub(crate) storage: Storage,
    pub(crate) view: BrowserView,
    pub(crate) window: Option<Window>,
    pub(crate) title: String,
    pub(crate) icons: PageIcons,
    /// The page, as long as it takes itself for visible although nobody saw it yet.
    pub(crate) never_shown: Option<String>,
    pub(crate) canvas: Canvas,
    pub(crate) prompts: Vec<Prompt>,
    pub(crate) dialogs: Vec<Dialog>,
    pub(crate) pulse: Pulse,
    /// The number by which extensions know its window, once anyone needed it.
    pub(crate) extension_window: Option<i64>,
    /// Whether it stays silent on every page, see `sound`.
    pub(crate) is_muted: bool,
    pub(crate) popups: BlockedPopups,
    pub(crate) find_bar: Option<FindBar>,
    /// Until its page shows that.
    pub(crate) crash: Option<Crash>,
    /// An error took the place of the page, but it is not known yet who describes it.
    pub(crate) has_new_error: bool,
    /// The way to the module that shows the document, and that also searches it.
    pub(crate) shown_by: Option<Access>,
    pub(crate) end: Option<End>,
}

/// CEF rounds coordinates to whole units, which are independent of the scale of the screen.
#[expect(
    clippy::cast_possible_truncation,
    reason = "positions in a window are small"
)]
pub(crate) fn pixels(length: f64) -> i32 {
    length.round() as i32
}

pub(crate) fn create_view(
    profile: &Profile,
    role: Role,
    address: &str,
    style: RuntimeStyle,
) -> Option<BrowserView> {
    create_view_in(&mut profile.context(), profile, role, address, style)
}

/// `context` is the storage that the page uses.
fn create_view_in(
    context: &mut RequestContext,
    profile: &Profile,
    role: Role,
    address: &str,
    style: RuntimeStyle,
) -> Option<BrowserView> {
    // Complete Chrome browsers have to stay transparent, see `canvas`.
    let backdrop = profile.backdrop.get();
    let backdrop = backdrop.filter(|_| style == RuntimeStyle::ALLOY);
    let settings = BrowserSettings {
        background_color: backdrop.map_or_default(|backdrop| canvas::opaque(backdrop.color)),
        // The address bar shows the zoom. Windows that a page opens take this over.
        chrome_zoom_bubble: cef::State::DISABLED,
        ..BrowserSettings::default()
    };
    let view = browser_view_create(
        Some(&mut MeowClient::new(role, profile.hooks.clone())),
        Some(&CefString::from(address)),
        Some(&settings),
        None,
        Some(context),
        Some(&mut TabView::new(style)),
    );
    if view.is_none() {
        error!("CEF did not create a view");
    }
    view
}

pub(crate) const EMPTY_PAGE: &str = "about:blank";

impl State {
    /// Creates the hidden window of a new tab.
    pub(crate) fn open_tab(&self, id: TabId, owner: WindowId, address: &str, storage: Storage) {
        let Some(owner) = self.window(owner) else {
            return;
        };
        let profile = &owner.profile;
        let can_show = profile.can_show(storage, address);
        let address = if can_show { address } else { EMPTY_PAGE };
        let before = owner.pages();
        let (role, style) = (Role::Tab(id), RuntimeStyle::CHROME);
        let view = match storage {
            Storage::Profile => create_view(profile, role, address, style),
            Storage::Accounts => {
                let create =
                    |context: &mut _| create_view_in(context, profile, role, address, style);
                let Some(view) = profile.accounts.with_context(create) else {
                    // The profile knows the user by another account.
                    self.emit_for_tab(id, TabEvent::Unloaded);
                    return self.emit_for_profile(profile.id, ProfileEvent::AccountsLost);
                };
                view
            }
        };
        if let Some(view) = view {
            open_window(self, id, Rc::clone(&owner), storage, view);
            self.expect_background(id, &owner, &before);
        }
    }

    pub(crate) fn storage_of(&self, tab: TabId) -> Storage {
        let tabs = self.tabs.borrow();
        let tab = tabs.iter().find(|known| known.id == tab);
        tab.map_or(Storage::Profile, |tab| tab.storage)
    }

    pub(crate) fn with_browser(&self, tab: TabId, action: impl FnOnce(&Browser)) {
        if let Some(browser) = self.tab_browser(tab) {
            action(&browser);
        }
    }

    /// A message of the page must not keep the user there.
    pub(crate) fn leave_page(&self, tab: TabId, action: impl FnOnce(&Browser)) {
        self.dismiss_messages(tab);
        self.with_browser(tab, action);
    }

    pub(crate) fn navigate(&self, tab: TabId, address: &str) {
        self.dismiss_messages(tab);
        let profile = self.window_of(tab).map(|window| Rc::clone(&window.profile));
        let storage = self.storage_of(tab);
        if profile.is_some_and(|profile| !profile.can_show(storage, address)) {
            return;
        }
        let browser = self.tab_browser(tab);
        if let Some(frame) = browser.and_then(|browser| browser.main_frame()) {
            frame.load_url(Some(&CefString::from(address)));
        }
    }
}

fn open_window(
    state: &State,
    id: TabId,
    owner: Rc<BrowserWindow>,
    storage: Storage,
    view: BrowserView,
) {
    state.tabs.borrow_mut().push(Tab {
        id,
        owner,
        storage,
        view,
        window: None,
        title: String::new(),
        icons: PageIcons::default(),
        never_shown: None,
        canvas: Canvas::default(),
        prompts: Vec::new(),
        dialogs: Vec::new(),
        pulse: Pulse::default(),
        extension_window: None,
        is_muted: false,
        popups: BlockedPopups::default(),
        find_bar: None,
        crash: None,
        has_new_error: false,
        shown_by: None,
        end: None,
    });
    window_create_top_level(Some(&mut TabWindow::new(id)));
}

wrap_browser_view_delegate! {
    struct TabView {
        style: RuntimeStyle,
    }

    impl ViewDelegate {
        fn on_theme_changed(&self, view: Option<&mut View>) {
            if let Some(view) = view {
                state::with(|state| state.restore_canvas(view));
            }
        }
    }

    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle {
            self.style
        }

        fn chrome_toolbar_type(&self, _view: Option<&mut BrowserView>) -> ChromeToolbarType {
            ChromeToolbarType::NONE
        }

        /// Without one, tabs that this one opens could not open any others.
        fn delegate_for_popup_browser_view(
            &self,
            _view: Option<&mut BrowserView>,
            _settings: Option<&BrowserSettings>,
            _client: Option<&mut Client>,
            is_devtools: i32,
        ) -> Option<BrowserViewDelegate> {
            (is_devtools == 0).then(|| TabView::new(self.style))
        }

        /// A page opened a new tab. Developer tools get a window of Chrome.
        fn on_popup_browser_view_created(
            &self,
            _view: Option<&mut BrowserView>,
            popup: Option<&mut BrowserView>,
            is_devtools: i32,
        ) -> i32 {
            let Some(popup) = popup.filter(|_| is_devtools == 0) else {
                return 0;
            };
            let opened = state::with(|state| {
                let expected = state.take_expected_tab()?;
                let owner = Rc::clone(&expected.owner);
                let storage = owner.profile.storage_of(&popup.browser()?);
                open_window(&state, expected.tab.id, owner, storage, popup.clone());
                state.report_opened(expected);
                Some(())
            });
            opened.flatten().is_some().into()
        }
    }
}

wrap_window_delegate! {
    struct TabWindow {
        id: TabId,
    }

    impl ViewDelegate {
        /// On Linux, windows that the user cannot resize only accept this size.
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            state::with(|state| state.tab_size(self.id)).unwrap_or_default()
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle {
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
            let owner = state::with(|state| state.window_of(self.id)?.native()).flatten();
            owner.filter(|_| !owner::IS_UNKNOWN_TO_CEF)
        }

        #[cfg(target_os = "linux")]
        fn linux_window_properties(
            &self,
            _window: Option<&mut Window>,
            properties: Option<&mut LinuxWindowProperties>,
        ) -> i32 {
            let owner = state::with(|state| state.window_of(self.id)).flatten();
            let described = owner.zip(properties);
            described.is_some_and(|(owner, properties)| owner.describe(properties)).into()
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            let area = state::with(|state| Some(state.window_of(self.id)?.page_area()));
            area.flatten().unwrap_or_default()
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            let view = state::with(|state| state.set_tab_window(self.id, window)).flatten();
            window.set_to_fill_layout();
            if let Some(owner) = state::with(|state| state.window_of(self.id)).flatten() {
                canvas::recolor_window(&owner, window);
                owner.identify(window);
                if let Some(main) = owner.native().filter(|_| owner::IS_UNKNOWN_TO_CEF) {
                    owner::change(window, &main);
                }
            }
            window.add_child_view(view.map(|view| View::from(&view)).as_mut());
        }

        fn on_theme_colors_changed(&self, window: Option<&mut Window>, _is_chrome_theme: i32) {
            let owner = state::with(|state| state.window_of(self.id)).flatten();
            if let (Some(owner), Some(window)) = (owner, window) {
                canvas::color_window(&owner, window);
            }
        }

        fn on_window_activation_changed(&self, _window: Option<&mut Window>, active: i32) {
            if active != 0 {
                post(Job::ReportShown(self.id));
            }
            self.post_for_window(Job::ReportWindow);
        }

        /// Window managers may place the window on their own, for example after the full screen.
        fn on_window_bounds_changed(&self, _window: Option<&mut Window>, bounds: Option<&Rect>) {
            let is_misplaced = state::with(|state| {
                state.place_find_bar(self.id);
                state.is_misplaced(self.id, bounds)
            });
            if is_misplaced == Some(true) {
                self.post_for_window(Job::Layout);
            }
        }

        /// A page entered or left the full screen.
        fn on_window_fullscreen_transition(
            &self,
            _window: Option<&mut Window>,
            is_completed: i32,
        ) {
            if is_completed != 0 {
                self.post_for_window(Job::Layout);
            }
        }
    }
}

impl TabWindow {
    fn post_for_window(&self, job: fn(WindowId) -> Job) {
        if let Some(window) = state::with(|state| state.window_of(self.id)).flatten() {
            post(job(window.id));
        }
    }
}
