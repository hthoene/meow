//! Requests that modules send themselves.

use std::sync::{Arc, Mutex, PoisonError};

use cef::{
    CefString, CefStringMultimap, Errorcode, ImplPostData, ImplPostDataElement, ImplRequest,
    ImplResponse, ImplUrlrequest, ImplUrlrequestClient, Request, Urlrequest, UrlrequestClient,
    UrlrequestStatus, WrapUrlrequestClient, post_data_create, post_data_element_create, rc::Rc,
    request_create, sys::cef_urlrequest_flags_t, urlrequest_create, wrap_urlrequest_client,
};
use meow_core::{ProfileEvent, ProfileId};
use meow_module_api::{
    Error, ErrorKind,
    network::{FetchId, FetchRequest, FetchResponse, FetchResult},
};
use tracing::warn;

use crate::state::{self, State};

/// The flag is unsigned on Linux and macOS, but signed on Windows.
const NO_CACHE: i32 = i32::from_ne_bytes(
    cef_urlrequest_flags_t::UR_FLAG_DISABLE_CACHE
        .0
        .to_ne_bytes(),
);

/// Shortly after the start, Chromium drops all connections once it has loaded its certificates.
const RETRIES: u8 = 2;

/// No module needs more, and all of it is kept in memory.
const MAX_SIZE_BYTES: u64 = 256 * 1024 * 1024;

impl State {
    pub(crate) fn fetch(&self, profile: ProfileId, id: FetchId, request: FetchRequest) {
        self.try_fetch(profile, id, Arc::new(request), RETRIES);
    }

    fn try_fetch(&self, profile: ProfileId, id: FetchId, request: Arc<FetchRequest>, retries: u8) {
        let Some(owner) = self.profile(profile) else {
            return;
        };
        let limit = request
            .max_size
            .unwrap_or(MAX_SIZE_BYTES)
            .min(MAX_SIZE_BYTES);
        let described = describe(&request);
        let mut client = Download::new(profile, id, limit, Arc::default(), request, retries);
        let running = described.and_then(|mut request| {
            let mut context = owner.context();
            urlrequest_create(Some(&mut request), Some(&mut client), Some(&mut context))
        });
        if let Some(running) = running {
            owner.fetches.borrow_mut().insert(id, running);
        } else {
            let cause = Error::new(ErrorKind::Io, "the request could not be sent");
            let result = FetchResult::new(id, Err(cause));
            self.emit_for_profile(profile, ProfileEvent::FetchFinished(result));
        }
    }

    pub(crate) fn cancel_fetch(&self, profile: ProfileId, id: FetchId) {
        let profile = self.profile(profile);
        let running = profile.and_then(|profile| profile.fetches.borrow().get(&id).cloned());
        if let Some(running) = running {
            running.cancel();
        }
    }

    fn finish_fetch(&self, profile: ProfileId, id: FetchId, outcome: Result<FetchResponse, Error>) {
        let Some(owner) = self.profile(profile) else {
            return;
        };
        owner.fetches.borrow_mut().remove(&id);
        let result = FetchResult::new(id, outcome);
        self.emit_for_profile(profile, ProfileEvent::FetchFinished(result));
    }
}

fn describe(request: &FetchRequest) -> Option<Request> {
    let described = request_create()?;
    let method = if request.method.is_empty() {
        "GET"
    } else {
        &request.method
    };
    let mut headers = CefStringMultimap::new();
    for (name, value) in &request.headers {
        headers.append(name, value);
    }
    let mut body = (!request.body.is_empty()).then(post_data_create).flatten();
    if let (Some(body), Some(mut element)) = (&body, post_data_element_create()) {
        element.set_to_bytes(request.body.len(), request.body.as_ptr());
        body.add_element(Some(&mut element));
    }
    let (address, method) = (CefString::from(&*request.url), CefString::from(method));
    described.set(
        Some(&address),
        Some(&method),
        body.as_mut(),
        Some(&mut headers),
    );
    // Without the flag for credentials, no cookies are sent or stored. Modules store what they need
    // themselves, so a second copy in the cache would be wasted.
    described.set_flags(NO_CACHE);
    Some(described)
}

wrap_urlrequest_client! {
    struct Download {
        profile: ProfileId,
        id: FetchId,
        limit_bytes: u64,
        body: Arc<Mutex<Body>>,
        request: Arc<FetchRequest>,
        retries: u8,
    }

    impl UrlrequestClient {
        fn on_download_data(
            &self,
            request: Option<&mut Urlrequest>,
            data: *const u8,
            data_length: usize,
        ) {
            let mut body = self.body.lock().unwrap_or_else(PoisonError::into_inner);
            let size = body.content.len().saturating_add(data_length);
            if u64::try_from(size).is_ok_and(|size| size <= self.limit_bytes) {
                body.content.extend_from_slice(received(&data, data_length));
            } else if let Some(request) = request.filter(|_| !body.is_too_large) {
                body.is_too_large = true;
                drop(body);
                request.cancel();
            }
        }

        fn on_request_complete(&self, request: Option<&mut Urlrequest>) {
            let Some(request) = request else { return };
            let body = {
                let mut body = self.body.lock().unwrap_or_else(PoisonError::into_inner);
                std::mem::take(&mut *body)
            };
            if self.retries > 0 && self.request.body.is_empty() && lost_connection(request) {
                let again = self.request.clone();
                state::with(|state| state.try_fetch(self.profile, self.id, again, self.retries - 1));
                return;
            }
            let outcome = outcome(request, body);
            state::with(|state| state.finish_fetch(self.profile, self.id, outcome));
        }
    }
}

#[derive(Default)]
struct Body {
    content: Vec<u8>,
    is_too_large: bool,
}

/// CEF's buffer, which is valid as long as the pointer that was passed to the callback.
#[expect(unsafe_code, reason = "CEF passes the data as a pointer")]
fn received(data: &*const u8, length: usize) -> &[u8] {
    if data.is_null() || length == 0 {
        return &[];
    }
    // SAFETY: CEF passes a buffer with this length that lives until the callback returns, and the
    // result cannot outlive the parameter of that callback.
    unsafe { std::slice::from_raw_parts(*data, length) }
}

fn outcome(request: &Urlrequest, body: Body) -> Result<FetchResponse, Error> {
    if body.is_too_large {
        return Err(Error::new(
            ErrorKind::LimitExceeded,
            "the response is too large",
        ));
    }
    match (request.request_status(), request.response()) {
        (UrlrequestStatus::SUCCESS, Some(response)) => {
            let mut headers = CefStringMultimap::new();
            response.header_map(Some(&mut headers));
            let headers: Vec<_> = headers
                .into_iter()
                .flat_map(|(name, values)| {
                    values.into_iter().map(move |value| (name.clone(), value))
                })
                .collect();
            let status = u16::try_from(response.status()).unwrap_or_default();
            let address = CefString::from(&response.url()).to_string();
            Ok(FetchResponse::new(status)
                .url(address)
                .headers(headers)
                .body(body.content))
        }
        (UrlrequestStatus::CANCELED, _) => Err(Error::new(
            ErrorKind::Interrupted,
            "the request was cancelled",
        )),
        _ => Err(failure(request.request_error())),
    }
}

/// Whether Chromium itself dropped the connection because its network settings changed.
fn lost_connection(request: &Urlrequest) -> bool {
    let code = request.request_error();
    request.request_status() == UrlrequestStatus::FAILED
        && [
            Errorcode::NETWORK_CHANGED,
            Errorcode::SOCKET_NOT_CONNECTED,
            Errorcode::CERT_DATABASE_CHANGED,
            Errorcode::CERT_VERIFIER_CHANGED,
        ]
        .contains(&code)
}

/// Names the cause by its number in Chromium, which reveals no address.
fn failure(code: Errorcode) -> Error {
    let code: cef::sys::cef_errorcode_t = code.into();
    warn!(code = code as i32, "a request of a module failed");
    Error::new(
        ErrorKind::Io,
        format!("the network failed with code {}", code as i32),
    )
}
