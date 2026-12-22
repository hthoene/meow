use std::{cell::RefCell, rc::Rc, sync::Arc};

use meow_module_api::network::{FetchId, FetchRequest};
use meow_ui_protocol::{ExtensionId, Privacy, Rect, TabId};
use serde_json::Value;

use crate::{Engine, Insets, PageCommand, WebHooks};

/// Records what the browser asks for.
#[derive(Default)]
struct Log {
    calls: Vec<String>,
    messages: Vec<Value>,
    next_id: u32,
}

#[derive(Clone, Default)]
pub(super) struct FakeEngine(Rc<RefCell<Log>>);

impl FakeEngine {
    fn log(&self, call: String) {
        self.0.borrow_mut().calls.push(call);
    }

    /// The calls and messages since the last time.
    pub(super) fn take(&self) -> (Vec<String>, Vec<Value>) {
        let mut log = self.0.borrow_mut();
        (
            std::mem::take(&mut log.calls),
            std::mem::take(&mut log.messages),
        )
    }
}

impl Engine for FakeEngine {
    fn open_tab(&self, address: &str) -> TabId {
        self.log(format!("open {address}"));
        let mut log = self.0.borrow_mut();
        log.next_id += 1;
        TabId(log.next_id)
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
    fn go_forward(&self, tab: TabId) {
        self.log(format!("forward {}", tab.0));
    }
    fn reload(&self, tab: TabId) {
        self.log(format!("reload {}", tab.0));
    }
    fn stop(&self, tab: TabId) {
        self.log(format!("stop {}", tab.0));
    }
    fn show_window(&self) {
        self.log("show window".to_owned());
    }
    fn minimize_window(&self) {
        self.log("minimize".to_owned());
    }
    fn toggle_maximize_window(&self) {
        self.log("maximize".to_owned());
    }
    fn close_window(&self) {
        self.log("close window".to_owned());
    }
    fn set_page_insets(&self, insets: Insets) {
        self.log(format!("top {}", insets.top));
    }
    fn set_dark(&self, _dark: bool) {}
    fn set_privacy(&self, privacy: &Privacy) {
        self.log(format!("cookies {}", privacy.block_third_party_cookies));
    }
    fn focus_interface(&self) {
        self.log("focus interface".to_owned());
    }
    fn send_to_interface(&self, message: &str) {
        let message = serde_json::from_str(message).unwrap();
        self.0.borrow_mut().messages.push(message);
    }
    fn open_extension_popup(&self, extension: &ExtensionId, _anchor: Rect) {
        self.log(format!("popup {}", extension.0));
    }
    fn set_extension_enabled(&self, extension: &ExtensionId, enabled: bool) {
        self.log(format!("enable {} {enabled}", extension.0));
    }
    fn remove_extension(&self, extension: &ExtensionId) {
        self.log(format!("remove {}", extension.0));
    }
    fn waker(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
    fn set_web_hooks(&self, _hooks: Arc<WebHooks>) {}
    fn update_isolated_scripts(&self) {}
    fn run_in_page(&self, tab: TabId, module: &str, _command: PageCommand) {
        self.log(format!("run in {} for {module}", tab.0));
    }
    fn fetch(&self, _id: FetchId, request: FetchRequest) {
        self.log(format!("fetch {}", request.url));
    }
    fn cancel_fetch(&self, _id: FetchId) {}
}
