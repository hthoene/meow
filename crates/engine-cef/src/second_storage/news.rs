//! What the hidden window reports, in the format of the developer tools.

use std::sync::Arc;

use cef::{
    Browser, CefString, DevToolsMessageObserver, ImplDevToolsMessageObserver,
    WrapDevToolsMessageObserver, rc::Rc as _, wrap_dev_tools_message_observer,
};
use meow_core::ProfileId;
use serde_json::Value;

use crate::state::{Job, post};

/// What the hidden window reports.
pub(crate) enum News {
    Answer {
        id: i32,
        succeeded: bool,
        answer: Value,
    },
    /// The window shows this address now.
    Opened(String),
    DatabaseChanged(String),
}

fn text_in(event: Option<&[u8]>, place: &str) -> Option<String> {
    let event: Value = serde_json::from_slice(event?).ok()?;
    Some(event.pointer(place)?.as_str()?.to_owned())
}

wrap_dev_tools_message_observer! {
    pub(super) struct Answers {
        profile: ProfileId,
    }

    // The observer must not go away while it is called.
    impl DevToolsMessageObserver {
        fn on_dev_tools_event(
            &self,
            _browser: Option<&mut Browser>,
            method: Option<&CefString>,
            event: Option<&[u8]>,
        ) {
            let method = method.map_or_default(CefString::to_string);
            let news = match method.as_str() {
                "Page.frameNavigated" => {
                    let Some(address) = text_in(event, "/frame/url") else { return };
                    News::Opened(address)
                }
                "Storage.indexedDBContentUpdated" | "Storage.indexedDBListUpdated" => {
                    let Some(origin) = text_in(event, "/origin") else { return };
                    News::DatabaseChanged(origin.trim_end_matches('/').to_owned())
                }
                _ => return,
            };
            post(Job::ReceiveNews(self.profile, Arc::new(news)));
        }

        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            id: i32,
            succeeded: i32,
            answer: Option<&[u8]>,
        ) {
            let answer = answer.and_then(|answer| serde_json::from_slice(answer).ok());
            let news = News::Answer {
                id,
                succeeded: succeeded != 0,
                answer: answer.unwrap_or_default(),
            };
            post(Job::ReceiveNews(self.profile, Arc::new(news)));
        }
    }
}
