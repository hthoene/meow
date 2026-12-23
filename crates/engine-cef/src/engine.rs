use std::{path::Path, rc::Rc, sync::Arc, time::Duration};

use cef::{Browser, ImplBrowser, Size};
use meow_core::{
    Anchor, Backdrop, BrowsingData, Certificate, ConnectionPrivacy, DownloadId, DownloadRequest,
    DownloadSettings, Engine, EngineEvent, EngineTool, ExtensionId, FindStep, Insets, Kept, Menu,
    ModulePlace, NewProfile, PageCommand, Permission, PermissionRequestId, PermissionSite, PopupId,
    ProfileEvent, ProfileId, Rect, Reminder, SitePermission, Sites, SuggestionWindow, TabId,
    TimeSpan, WebsitePrivacy, WindowContent, WindowId, ZoomStep,
};
use meow_module_api::{
    network::{FetchId, FetchRequest},
    tabs::Timestamp,
};

use crate::{
    manage::Change,
    popup, privacy,
    profile::Profile,
    quiet::Purpose,
    redirect,
    state::{Job, State, post, post_delayed},
    suggestions,
    tab::{self, EMPTY_PAGE},
    window::BrowserWindow,
    zoom,
};

/// Chromium, controlled through CEF.
#[expect(
    missing_debug_implementations,
    reason = "the state consists of objects of CEF"
)]
pub struct CefEngine {
    state: Rc<State>,
}

impl CefEngine {
    pub(crate) fn new(state: Rc<State>) -> Self {
        Self { state }
    }

    fn with_profile(&self, profile: ProfileId, action: impl FnOnce(&Profile)) {
        if let Some(profile) = self.state.profile(profile) {
            action(&profile);
        }
    }

    fn with_window(&self, window: WindowId, action: impl FnOnce(&BrowserWindow)) {
        if let Some(window) = self.state.window(window) {
            action(&window);
        }
    }

    fn with_browser(&self, tab: TabId, action: impl FnOnce(&Browser)) {
        if let Some(browser) = self.state.tab_browser(tab) {
            action(&browser);
        }
    }
}

impl Engine for CefEngine {
    fn open_profile(&self, profile: NewProfile) {
        self.state.open_profile(profile);
    }

    fn close_profile(&self, profile: ProfileId) {
        self.state.close_profile(profile);
    }

    fn await_release(&self, profile: ProfileId, folder: &Path) {
        self.state.await_release(profile, folder);
    }

    fn end_release(&self, folder: &Path) {
        self.state.end_conversion(folder);
    }

    fn keeps_open(&self, folder: &Path) -> bool {
        self.state.first_profile.is(folder)
    }

    fn can_protect_profiles(&self) -> bool {
        redirect::is_available()
    }

    fn set_backdrop(&self, profile: ProfileId, backdrop: Backdrop) {
        self.with_profile(profile, |profile| {
            self.state.set_backdrop(profile, backdrop)
        });
    }

    fn set_website_privacy(&self, profile: ProfileId, privacy: &WebsitePrivacy) {
        self.with_profile(profile, |profile| {
            let has_google_key = self.state.google_key.is_some();
            privacy::protect_profile(&profile.context(), privacy, has_google_key);
        });
    }

    fn set_connection_privacy(&self, privacy: &ConnectionPrivacy) {
        privacy::protect_connections(privacy);
    }

    fn waker(&self, profile: ProfileId) -> Box<dyn Fn() + Send + Sync> {
        Box::new(move || {
            post(Job::Emit(Arc::new(move || EngineEvent::Profile {
                profile,
                event: ProfileEvent::Woken,
            })));
        })
    }

    fn application_waker(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| post(Job::Emit(Arc::new(|| EngineEvent::Woken))))
    }

    fn remind(&self, profile: ProfileId, reminder: Reminder, delay: Duration) {
        let remind = move || EngineEvent::Profile {
            profile,
            event: ProfileEvent::Reminded(reminder),
        };
        let delay = i64::try_from(delay.as_millis()).unwrap_or(i64::MAX);
        post_delayed(Job::Emit(Arc::new(remind)), delay);
    }

    fn update_isolated_scripts(&self, profile: ProfileId) {
        self.state.update_isolated_scripts(profile);
    }

    fn set_extension_enabled(&self, profile: ProfileId, extension: &ExtensionId, enabled: bool) {
        let change = if enabled {
            Change::Enable
        } else {
            Change::Disable
        };
        self.state.change_extension(profile, extension, change);
    }

    fn fetch(
        &self,
        profile: ProfileId,
        id: FetchId,
        request: FetchRequest,
        sites: Sites,
        kept: Kept,
    ) {
        self.state.fetch(profile, id, request, sites, kept);
    }

    fn cancel_fetch(&self, profile: ProfileId, id: FetchId) {
        self.state.cancel_fetch(profile, id);
    }

    fn set_download_settings(&self, profile: ProfileId, settings: &DownloadSettings) {
        self.state.set_download_settings(profile, settings);
    }

    fn control_download(&self, profile: ProfileId, id: DownloadId, request: DownloadRequest) {
        self.state.control_download(profile, id, request);
    }

    fn clear_data(&self, window: WindowId, span: TimeSpan, data: BrowsingData) {
        self.state.clear_data(window, span, data);
    }

    fn forget_visits(&self, profile: ProfileId, address: &str, day: Timestamp) {
        self.state.forget_visits(profile, address, day);
    }

    fn measure_cache(&self, profile: ProfileId) {
        self.state.measure_cache(profile);
    }

    fn open_window(&self, profile: ProfileId, content: WindowContent) -> WindowId {
        self.state.open_window(profile, content)
    }

    fn show_window(&self, window: WindowId) {
        self.with_window(window, BrowserWindow::show);
    }

    fn focus_window(&self, window: WindowId) {
        self.with_window(window, BrowserWindow::bring_to_front);
    }

    fn minimize_window(&self, window: WindowId) {
        self.with_window(window, BrowserWindow::minimize);
    }

    fn toggle_maximize_window(&self, window: WindowId) {
        self.with_window(window, BrowserWindow::toggle_maximized);
    }

    fn close_window(&self, window: WindowId) {
        // CEF cancels downloads only after this call as well. Otherwise Chromium would ask about them.
        post(Job::CloseWindow {
            id: window,
            force: false,
        });
    }

    fn discard_window(&self, window: WindowId) {
        post(Job::CloseWindow {
            id: window,
            force: true,
        });
    }

    fn set_page_insets(&self, window: WindowId, insets: Insets) {
        self.with_window(window, |window| self.state.set_insets(window, insets));
    }

    fn focus_interface(&self, window: WindowId) {
        self.with_window(window, BrowserWindow::focus_interface);
    }

    fn send_to_interface(&self, window: WindowId, message: &str) {
        self.with_window(window, |window| window.send_to_interface(message));
    }

    fn send_to_page(&self, window: WindowId, address: &str, message: &str) {
        self.with_window(window, |window| window.send_to_page(address, message));
    }

    fn control_suggestions(&self, window: WindowId, action: SuggestionWindow) {
        self.with_window(window, |window| suggestions::control(window, action));
    }

    fn open_extension_popup(&self, window: WindowId, extension: &ExtensionId, anchor: Anchor) {
        self.with_window(window, |window| {
            popup::open_extension(&self.state, window, extension, anchor);
        });
    }

    fn send_to_menu(&self, window: WindowId, message: &str) {
        self.with_window(window, |window| window.popup.send(message));
    }

    fn open_menu(&self, window: WindowId, menu: Menu, anchor: Anchor) {
        self.with_window(window, |window| popup::open_menu(window, menu, anchor));
    }

    fn show_card(&self, window: WindowId, card: Menu, place: Rect, focus: bool) {
        self.with_window(window, |owner| popup::show_card(owner, card, place, focus));
    }

    fn open_panel(&self, window: WindowId, address: &str, anchor: Anchor) {
        self.with_window(window, |window| popup::open_panel(window, address, anchor));
    }

    fn send_to_module_page(
        &self,
        place: ModulePlace,
        module: &str,
        message: &str,
        kept: Arc<Kept>,
    ) {
        self.state.send_to_module_page(place, module, message, kept);
    }

    fn close_popup(&self, window: WindowId) {
        self.with_window(window, popup::close);
    }

    fn remove_extension(&self, window: WindowId, extension: &ExtensionId) {
        self.with_window(window, |known| {
            let change = Change::Remove { asks_in: window };
            self.state
                .change_extension(known.profile.id, extension, change);
        });
    }

    fn next_tab_id(&self) -> TabId {
        self.state.next_tab_id()
    }

    fn open_tab(&self, tab: TabId, window: WindowId, address: &str) {
        if let Some(window) = self.state.window(window) {
            let address = Some(address).filter(|address| window.profile.can_show(address));
            tab::open(&self.state, tab, &window, address.unwrap_or(EMPTY_PAGE));
        }
    }

    fn close_tab(&self, tab: TabId) {
        self.state.close_tab(tab, false);
    }

    fn show_tab(&self, tab: TabId) {
        self.state.show_tab(tab);
    }

    fn navigate(&self, tab: TabId, address: &str) {
        self.state.navigate(tab, address);
    }

    fn go_back(&self, tab: TabId) {
        self.with_browser(tab, ImplBrowser::go_back);
    }

    fn go_forward(&self, tab: TabId) {
        self.with_browser(tab, ImplBrowser::go_forward);
    }

    fn reload(&self, tab: TabId) {
        self.with_browser(tab, ImplBrowser::reload);
    }

    fn reload_unless_edited(&self, tab: TabId) {
        self.state.ask_if_unused(tab, Purpose::Reload);
    }

    fn ask_if_unused(&self, tab: TabId) {
        self.state.ask_if_unused(tab, Purpose::Tell);
    }

    fn close_quietly(&self, tab: TabId) {
        self.state.close_quietly(tab);
    }

    fn sleep_tab(&self, tab: TabId) {
        self.state.sleep_tab(tab);
    }

    fn stop(&self, tab: TabId) {
        self.with_browser(tab, ImplBrowser::stop_load);
    }

    fn answer_permission(&self, tab: TabId, request: PermissionRequestId, allow: bool) {
        self.state.answer_permission(tab, request, allow);
    }

    fn forget_permissions(
        &self,
        profile: ProfileId,
        site: &PermissionSite,
        permissions: &[Permission],
    ) {
        self.state.forget_permissions(profile, site, permissions);
    }

    fn decide_permission(&self, profile: ProfileId, site: &PermissionSite, new: SitePermission) {
        self.state.decide_permission(profile, site, new);
    }

    fn permissions(&self, profile: ProfileId, page: &str) -> Vec<SitePermission> {
        self.state.permissions(profile, page)
    }

    fn decided_permissions(&self, profile: ProfileId) -> Vec<(PermissionSite, SitePermission)> {
        self.state.decided_permissions(profile)
    }

    fn certificate(&self, tab: TabId) -> Option<Certificate> {
        self.state.certificate(tab)
    }

    fn open_blocked_popup(&self, tab: TabId, popup: PopupId) {
        self.state.open_blocked_popup(tab, popup);
    }

    fn open_find_bar(&self, tab: TabId) {
        self.state.open_find_bar(tab);
    }

    fn show_find_bar(&self, tab: TabId, width: f64, height: f64) {
        let (width, height) = (tab::pixels(width), tab::pixels(height));
        self.state.show_find_bar(tab, Size { width, height });
    }

    fn focus_find_bar(&self, tab: TabId) {
        self.state.focus_find_bar(tab);
    }

    fn close_find_bar(&self, tab: TabId) {
        self.state.close_find_bar(tab);
    }

    fn find(&self, tab: TabId, text: &str, step: FindStep) {
        self.state.find(tab, text, step);
    }

    fn stop_finding(&self, tab: TabId) {
        self.state.stop_finding(tab, true);
    }

    fn zoom(&self, tab: TabId, step: ZoomStep) {
        self.with_browser(tab, |browser| zoom::change(browser, step));
    }

    fn open_tool(&self, tab: TabId, tool: EngineTool) {
        self.state.open_tool(tab, tool);
    }

    fn download(&self, tab: TabId, address: &str) {
        self.state.download(tab, address);
    }

    fn run_in_page(
        &self,
        tab: TabId,
        module: &str,
        sites: Sites,
        command: PageCommand,
        kept: Kept,
    ) {
        self.state.run_in_page(tab, module, &sites, command, kept);
    }
}
