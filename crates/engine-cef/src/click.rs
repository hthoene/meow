//! Tells an extension without a popup that the user clicked its icon.
//!
//! Chrome only does that for its own toolbar. The event exists in the background worker of the
//! extension, and the protocol of the developer tools leads there from any page of the extension.

use cef::{
    Browser, DevToolsMessageObserver, ImplBrowser, ImplBrowserHost, ImplDevToolsMessageObserver,
    WrapDevToolsMessageObserver, rc::Rc, wrap_dev_tools_message_observer,
};
use meow_core::WindowId;
use serde_json::{Value, json};

use crate::state::{self, Job, post};

const ATTACH_ID: i32 = 1;
const DISPATCH_ID: i32 = 2;
const DISPATCH: &str = "\
chrome.tabs.query({ active: true, lastFocusedWindow: true })
  .then(([tab]) => { chrome.action.onClicked.dispatch(tab); });";

/// `page` shows any page of the extension whose worker runs.
pub(crate) fn dispatch(window: WindowId, page: &Browser) {
    let Some(host) = page.host() else { return };
    let registration = host.add_dev_tools_message_observer(Some(&mut Worker::new(window)));
    let window = state::with(|state| state.window(window)).flatten();
    if let Some(window) = window {
        window.popup.click_observer.set(registration);
    }
    send(
        page,
        &json!({
            "id": ATTACH_ID,
            "method": "Target.setAutoAttach",
            "params": { "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true },
        }),
    );
}

fn send(page: &Browser, message: &Value) {
    if let Some(host) = page.host() {
        host.send_dev_tools_message(Some(message.to_string().as_bytes()));
    }
}

wrap_dev_tools_message_observer! {
    struct Worker {
        window: WindowId,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_message(
            &self,
            browser: Option<&mut Browser>,
            message: Option<&[u8]>,
        ) -> i32 {
            let (Some(browser), Some(message)) = (browser, message) else {
                return 0;
            };
            let message: Value = serde_json::from_slice(message).unwrap_or_default();
            let text = |path| message.pointer(path).and_then(Value::as_str);
            if message.get("id") == Some(&DISPATCH_ID.into()) {
                post(Job::ClosePopup(self.window));
            } else if text("/method") == Some("Target.attachedToTarget")
                && text("/params/targetInfo/type") == Some("service_worker")
            {
                let evaluate = json!({
                    "id": DISPATCH_ID,
                    "sessionId": text("/params/sessionId"),
                    "method": "Runtime.evaluate",
                    "params": {
                        "expression": DISPATCH,
                        "awaitPromise": true,
                        "userGesture": true,
                    },
                });
                send(browser, &evaluate);
            }
            1
        }
    }
}
