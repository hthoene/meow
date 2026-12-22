//! Single questions in the protocol of the developer tools.

use std::{cell::Cell, rc::Rc as Shared};

use cef::{
    Browser, DevToolsMessageObserver, ImplBrowser, ImplBrowserHost, ImplDevToolsMessageObserver,
    WrapDevToolsMessageObserver, rc::Rc, wrap_dev_tools_message_observer,
};
use serde_json::{Value, json};

/// Others who use the same connection count from one.
const REQUEST_ID: i32 = i32::MAX;

/// Only for methods that the main process answers before the call returns.
pub(crate) fn request(
    browser: &Browser,
    method: &str,
    params: &Value,
    session: Option<&str>,
) -> Option<Value> {
    let host = browser.host()?;
    let mut message = json!({ "id": REQUEST_ID, "method": method, "params": params });
    if let (Some(session), Some(message)) = (session, message.as_object_mut()) {
        message.insert("sessionId".to_owned(), session.into());
    }
    let answer = Shared::new(Cell::new(None));
    let mut observer = Answer::new(Shared::clone(&answer));
    let registration = host.add_dev_tools_message_observer(Some(&mut observer));
    host.send_dev_tools_message(Some(message.to_string().as_bytes()));
    drop(registration);
    answer.take()
}

wrap_dev_tools_message_observer! {
    struct Answer {
        result: Shared<Cell<Option<Value>>>,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_message(
            &self,
            _browser: Option<&mut Browser>,
            message: Option<&[u8]>,
        ) -> i32 {
            let message = message.and_then(|message| serde_json::from_slice(message).ok());
            let mut message: Value = message.unwrap_or_default();
            if message.get("id") == Some(&REQUEST_ID.into())
                && let Some(result) = message.get_mut("result")
            {
                self.result.set(Some(result.take()));
            }
            1
        }
    }
}
