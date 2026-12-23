//! Answers a request with content from memory instead of the network.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use cef::{
    Callback, CefString, ImplResourceHandler, ImplResponse, Request, ResourceHandler,
    ResourceReadCallback, Response, WrapResourceHandler, rc::Rc, wrap_resource_handler,
};
use meow_core::Kept;
use meow_module_api::pages::Resource;

wrap_resource_handler! {
    pub(crate) struct Answer {
        status: i32,
        resource: Arc<Resource>,
        // Who may read the answer besides documents from the same place.
        reader: String,
        // What a document in the answer may load.
        policy: Option<&'static str>,
        position: Arc<AtomicUsize>,
        // Free again once the page has read the answer.
        _kept: Arc<Kept>,
    }

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut i32>,
            _callback: Option<&mut Callback>,
        ) -> i32 {
            if let Some(handle_request) = handle_request {
                *handle_request = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            if let Some(response) = response {
                response.set_status(self.status);
                response.set_mime_type(Some(&CefString::from(&*self.resource.mime)));
                let policy = self.policy.map(|policy| ("Content-Security-Policy", policy));
                let headers = [
                    ("Access-Control-Allow-Origin", &*self.reader),
                    ("Access-Control-Allow-Credentials", "true"),
                    ("Cache-Control", "no-store"),
                ];
                for (name, value) in headers.into_iter().chain(policy) {
                    let (name, value) = (CefString::from(name), CefString::from(value));
                    response.set_header_by_name(Some(&name), Some(&value), 1);
                }
            }
            if let Some(response_length) = response_length {
                *response_length = i64::try_from(self.resource.body.len()).unwrap_or(-1);
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: i32,
            bytes_read: Option<&mut i32>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> i32 {
            let position = self.position.load(Ordering::Relaxed);
            let rest = self.resource.body.get(position..).unwrap_or_default();
            let space = usize::try_from(bytes_to_read).unwrap_or_default();
            let part = rest.get(..space).unwrap_or(rest);
            let count = if data_out.is_null() { 0 } else { copy(part, data_out) };
            self.position.store(position + count, Ordering::Relaxed);
            if let Some(bytes_read) = bytes_read {
                *bytes_read = i32::try_from(count).unwrap_or_default();
            }
            (count > 0).into()
        }
    }
}

impl Answer {
    /// `reader` is the address of the document that asks.
    pub(crate) fn create(
        status: i32,
        resource: Arc<Resource>,
        reader: Option<&str>,
        policy: Option<&'static str>,
        kept: Arc<Kept>,
    ) -> ResourceHandler {
        let mut parts = reader.unwrap_or_default().splitn(4, '/');
        let origin = match (parts.next(), parts.next(), parts.next()) {
            (Some(scheme), Some(""), Some(host)) => format!("{scheme}//{host}"),
            _ => "*".to_owned(),
        };
        Self::new(status, resource, origin, policy, Arc::default(), kept)
    }
}

/// Returns the number of bytes.
#[expect(unsafe_code, reason = "CEF passes its buffer as a pointer")]
fn copy(part: &[u8], target: *mut u8) -> usize {
    // SAFETY: CEF's buffer has room for `bytes_to_read` bytes, to which `read` limits the part. It
    // belongs to CEF, so it cannot overlap with the content.
    unsafe { std::ptr::copy_nonoverlapping(part.as_ptr(), target, part.len()) };
    part.len()
}
