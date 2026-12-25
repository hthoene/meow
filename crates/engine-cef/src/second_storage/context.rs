//! The context of the second storage together with what follows its requests.
#![expect(
    unsafe_code,
    reason = "the crate `cef` lacks the function that shares a storage"
)]

use cef::{
    Browser, CefString, Frame, ImplRequestContext, ImplRequestContextHandler, Request,
    RequestContext, RequestContextHandler, ResourceRequestHandler, WrapRequestContextHandler,
    rc::{ConvertReturnValue, Rc},
    sys, wrap_request_context_handler,
};

use crate::{hooks::Hooks, web_requests};

/// Another context for the same storage, with which modules see the requests of service workers.
pub(super) fn follow(context: &RequestContext, hooks: &Hooks) -> Option<RequestContext> {
    let handler = WorkerRequests::new(hooks.clone());
    // CEF takes over a reference to both.
    // SAFETY: both have a reference of their own for the call.
    let shared = unsafe {
        context.add_ref();
        handler.add_ref();
        sys::cef_request_context_cef_create_context_shared(
            ImplRequestContext::get_raw(context),
            ImplRequestContextHandler::get_raw(&handler),
        )
    };
    (!shared.is_null()).then(|| shared.wrap_result())
}

wrap_request_context_handler! {
    struct WorkerRequests {
        hooks: Hooks,
    }

    impl RequestContextHandler {
        /// Requests that belong to no tab.
        fn resource_request_handler(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _is_navigation: i32,
            _is_download: i32,
            initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            // Requests with a browser are already handled by its client.
            let request = request.filter(|_| browser.is_none())?;
            web_requests::worker_handler(&self.hooks, frame.as_deref(), request, initiator)
        }
    }
}
