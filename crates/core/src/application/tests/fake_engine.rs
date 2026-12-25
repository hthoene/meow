//! An engine that writes down what it is asked for.

use std::{
    cell::RefCell, collections::VecDeque, ffi::OsString, path::Path, rc::Rc, sync::Arc,
    time::Duration,
};

use meow_module_api::{
    network::{FetchId, FetchRequest},
    tabs::Timestamp,
};
use meow_ui_protocol::{Anchor, ExtensionId};
use serde_json::Value;

use super::fake_accounts::AccountCall;
use crate::{
    Backdrop, BrowsingData, Certificate, ConnectionPrivacy, DialogId, DownloadId, DownloadRequest,
    DownloadSettings, DragImage, Engine, EngineTool, FindStep, Insets, Kept, Menu, ModulePlace,
    NewProfile, PageAction, PageCommand, Permission, PermissionRequestId, PermissionSite, Point,
    PointerSpot, PopupId, ProfileId, QuestionAnswer, Rect, Reminder, RestartReason, SitePermission,
    Sites, Storage, SuggestionWindow, TabId, TabMover, TabPages, TimeSpan, UpdateService,
    UpdateSettings, UpdateStatus, WebsitePrivacy, WindowContent, WindowId, WindowPlace, ZoomStep,
};

/// Records what the browser asks for.
#[derive(Default)]
pub(super) struct Log {
    pub(super) calls: Vec<String>,
    pub(super) messages: Vec<(WindowId, Value)>,
    pub(super) profiles: Vec<NewProfile>,
    /// The folder name of the profile that never closes completely.
    pub(super) kept: Option<OsString>,
    /// What the user decided for websites.
    pub(super) decided: Vec<(PermissionSite, SitePermission)>,
    /// What every tab can return to.
    pub(super) pages: TabPages,
    pub(super) account_calls: VecDeque<AccountCall>,
    last_window: u32,
    pub(super) last_tab: u32,
}

#[derive(Clone, Default)]
pub(super) struct FakeEngine(pub(super) Rc<RefCell<Log>>);

impl FakeEngine {
    pub(super) fn log(&self, call: String) {
        self.0.borrow_mut().calls.push(call);
    }
}

impl Engine for FakeEngine {
    fn open_profile(&self, profile: NewProfile) {
        self.0.borrow_mut().profiles.push(profile);
    }
    fn close_profile(&self, profile: ProfileId) {
        self.log(format!("close profile {}", profile.0));
    }
    fn await_release(&self, profile: ProfileId, _folder: &Path) {
        self.log(format!("await release of {}", profile.0));
    }
    fn end_release(&self, _folder: &Path) {}

    fn keeps_open(&self, folder: &Path) -> bool {
        let kept = self.0.borrow().kept.clone();
        kept.is_some() && folder.file_name() == kept.as_deref()
    }
    fn can_protect_profiles(&self) -> bool {
        true
    }
    fn set_backdrop(&self, _profile: ProfileId, _backdrop: Backdrop) {}
    fn set_website_privacy(&self, _profile: ProfileId, privacy: &WebsitePrivacy) {
        self.log(format!("cookies {}", privacy.block_third_party_cookies));
    }
    fn set_connection_privacy(&self, _privacy: &ConnectionPrivacy) {
        self.log("connections".to_owned());
    }
    fn waker(&self, _profile: ProfileId) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
    fn application_waker(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
    fn remind(&self, _profile: ProfileId, _reminder: Reminder, _delay: Duration) {}
    fn update_isolated_scripts(&self, _profile: ProfileId) {}
    fn set_extension_enabled(&self, _profile: ProfileId, extension: &ExtensionId, enabled: bool) {
        self.log(format!("enable {} {enabled}", extension.0));
    }
    fn fetch(
        &self,
        profile: ProfileId,
        _id: FetchId,
        request: FetchRequest,
        _sites: Sites,
        _kept: Kept,
    ) {
        self.log(format!("fetch {} in {}", request.url, profile.0));
    }
    fn cancel_fetch(&self, _profile: ProfileId, _id: FetchId) {}
    fn set_download_settings(&self, _profile: ProfileId, settings: &DownloadSettings) {
        self.log(format!("downloads {:?}", settings.folder));
    }
    fn control_download(&self, profile: ProfileId, id: DownloadId, request: DownloadRequest) {
        self.log(format!("{request:?} {} in {}", id.0, profile.0));
    }

    fn clear_data(&self, _window: WindowId, span: TimeSpan, data: BrowsingData) {
        self.log(format!("clear {span:?} {data:?}"));
    }
    fn forget_visits(&self, _profile: ProfileId, address: &str, _day: Timestamp) {
        self.log(format!("forget {address}"));
    }
    fn measure_cache(&self, _profile: ProfileId) {}
    fn import_passwords(&self, profile: ProfileId, file: &Path) {
        let name = file.file_name().unwrap().display();
        self.log(format!("import {name} in {}", profile.0));
    }

    fn open_window(
        &self,
        profile: ProfileId,
        content: WindowContent,
        place: Option<WindowPlace>,
    ) -> WindowId {
        self.log(match content {
            WindowContent::App(app) => format!("open app {} for {}", app.title, app.address),
            WindowContent::Browser => match place {
                Some(place) => format!("open window in {} at {:?}", profile.0, place.area),
                None => format!("open window in {}", profile.0),
            },
            WindowContent::ProfileChoice => "ask for a profile".to_owned(),
        });
        let mut log = self.0.borrow_mut();
        log.last_window += 1;
        WindowId(log.last_window)
    }
    fn show_window(&self, window: WindowId) {
        self.log(format!("show window {}", window.0));
    }
    fn focus_window(&self, window: WindowId) {
        self.log(format!("focus window {}", window.0));
    }
    fn minimize_window(&self, window: WindowId) {
        self.log(format!("minimize {}", window.0));
    }
    fn toggle_maximize_window(&self, window: WindowId) {
        self.log(format!("maximize {}", window.0));
    }
    fn close_window(&self, window: WindowId) {
        self.log(format!("close window {}", window.0));
    }
    fn discard_window(&self, window: WindowId) {
        self.log(format!("discard window {}", window.0));
    }
    fn set_page_insets(&self, _window: WindowId, insets: Insets) {
        self.log(format!("top {}", insets.top));
    }
    fn focus_interface(&self, window: WindowId) {
        self.log(format!("focus interface {}", window.0));
    }
    fn send_to_interface(&self, window: WindowId, message: &str) {
        let message = serde_json::from_str(message).unwrap();
        self.0.borrow_mut().messages.push((window, message));
    }
    fn send_to_page(&self, window: WindowId, _address: &str, message: &str) {
        self.send_to_interface(window, message);
    }
    fn control_suggestions(&self, window: WindowId, action: SuggestionWindow) {
        self.log(format!("suggestions in {}: {action:?}", window.0));
    }
    fn send_to_menu(&self, window: WindowId, message: &str) {
        self.send_to_interface(window, message);
    }
    fn open_extension_popup(&self, _window: WindowId, extension: &ExtensionId, _anchor: Anchor) {
        self.log(format!("popup {}", extension.0));
    }
    fn open_menu(&self, window: WindowId, menu: Menu, _anchor: Anchor) {
        self.log(format!("menu {menu:?} in {}", window.0));
    }
    fn show_card(&self, window: WindowId, card: Menu, _place: Rect, focus: bool) {
        self.log(format!("card {card:?} in {} {focus}", window.0));
    }
    fn open_panel(&self, window: WindowId, address: &str, _anchor: Anchor) {
        self.log(format!("panel {address} in {}", window.0));
    }
    fn send_to_module_page(
        &self,
        place: ModulePlace,
        module: &str,
        message: &str,
        _kept: Arc<Kept>,
    ) {
        self.log(format!("to {module} in {place:?}: {message}"));
    }
    fn close_popup(&self, window: WindowId) {
        self.log(format!("close popup in {}", window.0));
    }
    fn remove_extension(&self, _window: WindowId, extension: &ExtensionId) {
        self.log(format!("remove {}", extension.0));
    }

    fn next_tab_id(&self) -> TabId {
        let mut log = self.0.borrow_mut();
        log.last_tab += 1;
        TabId(log.last_tab)
    }
    fn open_tab(&self, _tab: TabId, window: WindowId, address: &str, storage: Storage) {
        self.log(match storage {
            Storage::Profile => format!("open {address} in {}", window.0),
            Storage::Accounts => format!("open {address} in {} with an account", window.0),
        });
    }
    fn close_tab(&self, tab: TabId) {
        self.log(format!("close {}", tab.0));
    }
    fn show_tab(&self, tab: TabId) {
        self.log(format!("show {}", tab.0));
    }
    fn navigate(&self, tab: TabId, address: &str) {
        self.log(format!("navigate {} {address}", tab.0));
    }
    fn go_back(&self, tab: TabId) {
        self.log(format!("back {}", tab.0));
    }
    fn tab_pages(&self, _tab: TabId) -> TabPages {
        self.0.borrow().pages.clone()
    }
    fn go_to_page(&self, tab: TabId, position: u32) {
        self.log(format!("go to page {position} of {}", tab.0));
    }
    fn go_forward(&self, tab: TabId) {
        self.log(format!("forward {}", tab.0));
    }
    fn reload(&self, tab: TabId) {
        self.log(format!("reload {}", tab.0));
    }
    fn reload_unless_edited(&self, tab: TabId) {
        self.log(format!("reload {} unless edited", tab.0));
    }
    fn ask_if_unused(&self, tab: TabId) {
        self.log(format!("ask {}", tab.0));
    }
    fn sleep_tab(&self, tab: TabId) {
        self.log(format!("sleep {}", tab.0));
    }
    fn close_quietly(&self, tab: TabId) {
        self.log(format!("close {} quietly", tab.0));
    }
    fn stop(&self, tab: TabId) {
        self.log(format!("stop {}", tab.0));
    }
    fn load_app_icons(&self, tab: TabId, address: &str) {
        self.log(format!("load icon {address} in {}", tab.0));
    }
    fn answer_permission(&self, tab: TabId, request: PermissionRequestId, allow: bool) {
        self.log(format!("permission {} in {}: {allow}", request.0, tab.0));
    }
    fn answer_dialog(&self, tab: TabId, dialog: DialogId, answer: &QuestionAnswer) {
        self.log(format!("dialog {} in {}: {answer:?}", dialog.0, tab.0));
    }
    fn forget_permissions(
        &self,
        _profile: ProfileId,
        site: &PermissionSite,
        permissions: &[Permission],
    ) {
        self.log(format!("forget {permissions:?} of {}", site.origin));
    }
    fn decide_permission(
        &self,
        _profile: ProfileId,
        site: &PermissionSite,
        permission: SitePermission,
    ) {
        let mut log = self.0.borrow_mut();
        let is_other = |known: &(PermissionSite, SitePermission)| {
            known.0 != *site || known.1.permission != permission.permission
        };
        log.decided.retain(is_other);
        log.decided.push((site.clone(), permission));
    }
    fn permissions(
        &self,
        _profile: ProfileId,
        _storage: Storage,
        page: &str,
    ) -> Vec<SitePermission> {
        let log = self.0.borrow();
        let own = log.decided.iter().filter(|(site, _)| site.page == page);
        own.map(|(_, permission)| *permission).collect()
    }
    fn decided_permissions(&self, _profile: ProfileId) -> Vec<(PermissionSite, SitePermission)> {
        self.0.borrow().decided.clone()
    }
    fn certificate(&self, _tab: TabId) -> Option<Certificate> {
        None
    }
    fn open_blocked_popup(&self, tab: TabId, popup: PopupId) {
        self.log(format!("open popup {} of {}", popup.0, tab.0));
    }
    fn show_error_page(&self, tab: TabId, page: &str) {
        self.log(format!("show error in {}: {page}", tab.0));
    }
    fn change_view(&self, _tab: TabId, _look: &str) {}
    fn open_find_bar(&self, tab: TabId, text: &str) {
        self.log(format!("open find bar of {} with {text:?}", tab.0));
    }
    fn show_find_bar(&self, tab: TabId, width: f64, height: f64) {
        self.log(format!("show find bar of {} with {width}x{height}", tab.0));
    }
    fn focus_find_bar(&self, tab: TabId) {
        self.log(format!("focus find bar of {}", tab.0));
    }
    fn close_find_bar(&self, tab: TabId) {
        self.log(format!("close find bar of {}", tab.0));
    }
    fn find(&self, tab: TabId, text: &str, step: FindStep) {
        self.log(format!("find {text} in {}: {step:?}", tab.0));
    }
    fn stop_finding(&self, tab: TabId) {
        self.log(format!("stop finding in {}", tab.0));
    }
    fn zoom(&self, tab: TabId, step: ZoomStep) {
        self.log(format!("{step:?} {}", tab.0));
    }
    fn control_page(&self, tab: TabId, action: PageAction) {
        self.log(format!("{action:?} {}", tab.0));
    }
    fn open_tool(&self, tab: TabId, tool: EngineTool) {
        self.log(format!("{tool:?} for {}", tab.0));
    }
    fn download(&self, tab: TabId, address: &str) {
        self.log(format!("download {address} in {}", tab.0));
    }
    fn run_in_page(
        &self,
        tab: TabId,
        module: &str,
        _sites: Sites,
        _command: PageCommand,
        _kept: Kept,
    ) {
        self.log(format!("run in {} for {module}", tab.0));
    }
}

/// All windows lie beside each other. The position tells which one it is and what is in it.
impl TabMover for FakeEngine {
    fn can_move_tabs(&self) -> bool {
        true
    }
    fn move_tab(&self, tab: TabId, window: WindowId) {
        self.log(format!("move {} to {}", tab.0, window.0));
    }
    fn locate(&self, _window: WindowId, point: Point, windows: &[WindowId]) -> PointerSpot {
        let mut windows = windows.iter();
        let window = windows.find(|window| point.x.total_cmp(&f64::from(window.0 * 1000)).is_eq());
        PointerSpot {
            desktop: (500, 400),
            interface: window.map(|window| (*window, Point { x: 0.0, y: point.y })),
        }
    }
    fn control_drag_image(&self, window: WindowId, action: DragImage) {
        self.log(match action {
            DragImage::Prepare => format!("prepare the image in {}", window.0),
            DragImage::Show { .. } => format!("show the image in {}", window.0),
            DragImage::Close => format!("close the image in {}", window.0),
        });
    }
}

/// Always has a new version.
impl UpdateService for FakeEngine {
    fn start(&mut self, _settings: &UpdateSettings, _changed: Box<dyn Fn() + Send + Sync>) {}
    fn status(&self) -> UpdateStatus {
        UpdateStatus::Ready {
            version: "9.0.0".to_owned(),
        }
    }
    fn configure(&self, settings: &UpdateSettings) {
        self.log(format!("updates {:?}", settings.mode));
    }
    fn check(&self) {}
    fn install(&self) {}
    fn set_restart(&self, reason: Option<RestartReason>) {
        self.log(format!("restart {reason:?}"));
    }
}
