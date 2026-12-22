//! Requests that modules send themselves.

use std::sync::{Arc, Mutex, PoisonError};

use cef::{
    CefString, CefStringMultimap, Errorcode, ImplPostData, ImplPostDataElement, ImplRequest,
    ImplResponse, ImplUrlrequest, ImplUrlrequestClient, Request, Urlrequest, UrlrequestClient,
    UrlrequestStatus, WrapUrlrequestClient, post_data_create, post_data_element_create, rc::Rc,
    request_create, sys::cef_urlrequest_flags_t, urlrequest_create, wrap_urlrequest_client,
};
use meow_core::{Kept, ProfileEvent, ProfileId, Sites};
use meow_module_api::{
    Error, ErrorKind, UrlPattern,
    network::{FetchId, FetchRequest, FetchResponse, FetchResult},
};
use tracing::warn;
use url::Url;

use crate::state::{self, State};

/// Without the flag for credentials, no cookies are sent or stored. Modules store what they need
/// themselves, so a second copy in the cache would be wasted. Redirects need a look at their target first.
/// The flags are unsigned on Linux and macOS, but signed on Windows.
const FLAGS: i32 = i32::from_ne_bytes(
    (cef_urlrequest_flags_t::UR_FLAG_DISABLE_CACHE.0
        | cef_urlrequest_flags_t::UR_FLAG_STOP_ON_REDIRECT.0)
        .to_ne_bytes(),
);

/// Shortly after the start, Chromium drops all connections once it has loaded its certificates.
const RETRIES: u8 = 2;
/// As many as Chromium follows.
const REDIRECTS: u8 = 20;

/// No module needs more, and all of it is kept in memory.
const MAX_SIZE_BYTES: u64 = 256 * 1024 * 1024;

/// One request of a module on its way through retries and redirects.
#[derive(Clone)]
struct Fetch {
    profile: ProfileId,
    id: FetchId,
    request: Arc<FetchRequest>,
    /// Where it may lead.
    sites: Sites,
    retries: u8,
    redirects: u8,
    /// What the module may still receive.
    kept: Arc<Mutex<Kept>>,
}

impl State {
    pub(crate) fn fetch(
        &self,
        profile: ProfileId,
        id: FetchId,
        request: FetchRequest,
        sites: Sites,
        kept: Kept,
    ) {
        self.try_fetch(Fetch {
            profile,
            id,
            request: Arc::new(request),
            sites,
            retries: RETRIES,
            redirects: REDIRECTS,
            kept: Arc::new(Mutex::new(kept)),
        });
    }

    fn try_fetch(&self, fetch: Fetch) {
        let (profile, id) = (fetch.profile, fetch.id);
        let Some(owner) = self.profile(profile) else {
            return;
        };
        let limit = fetch
            .request
            .max_size
            .unwrap_or(MAX_SIZE_BYTES)
            .min(MAX_SIZE_BYTES);
        let described = describe(&fetch.request);
        let mut client = Download::new(fetch, limit, Arc::default());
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
    described.set_flags(FLAGS);
    Some(described)
}

wrap_urlrequest_client! {
    struct Download {
        fetch: Fetch,
        limit_bytes: u64,
        body: Arc<Mutex<Body>>,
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
            let fits = u64::try_from(size).is_ok_and(|size| size <= self.limit_bytes);
            if !body.is_too_large && fits && self.fetch.has_room(data_length) {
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
            let mut fetch = self.fetch.clone();
            if fetch.retries > 0 && fetch.request.body.is_empty() && lost_connection(request) {
                fetch.retries -= 1;
                state::with(|state| state.try_fetch(fetch));
                return;
            }
            let outcome = match redirect(request, &fetch) {
                Some(Ok(next)) => {
                    fetch.request = Arc::new(next);
                    fetch.redirects -= 1;
                    state::with(|state| state.try_fetch(fetch));
                    return;
                }
                Some(Err(cause)) => Err(cause),
                None => outcome(request, body),
            };
            state::with(|state| state.finish_fetch(fetch.profile, fetch.id, outcome));
        }
    }
}

impl Fetch {
    fn has_room(&self, more_bytes: usize) -> bool {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.grow(more_bytes).is_ok()
    }
}

#[derive(Default)]
struct Body {
    content: Vec<u8>,
    is_too_large: bool,
}

/// The request that follows if a website answered with a redirect.
fn redirect(answered: &Urlrequest, fetch: &Fetch) -> Option<Result<FetchRequest, Error>> {
    let response = answered.response()?;
    let status = response.status();
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let target = response.header_by_name(Some(&CefString::from("Location")));
    let target = CefString::from(&target).to_string();
    if target.is_empty() {
        return None;
    }
    if fetch.redirects == 0 {
        return Some(Err(Error::new(ErrorKind::Io, "too many redirects")));
    }
    Some(follow(&fetch.request, status, &target, &fetch.sites))
}

/// Continues like a page would. The user agreed to certain websites only, so nothing else may be asked.
fn follow(
    request: &FetchRequest,
    status: i32,
    target: &str,
    sites: &[UrlPattern],
) -> Result<FetchRequest, Error> {
    let invalid = |_| Error::new(ErrorKind::Io, "the redirect leads nowhere");
    let from = Url::parse(&request.url).map_err(invalid)?;
    let to = from.join(target).map_err(invalid)?;
    let is_web = matches!(to.scheme(), "http" | "https");
    if !is_web || !sites.iter().any(|site| site.matches(to.as_str())) {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            "the module has no access to the website of the redirect",
        ));
    }
    let mut next = request.clone();
    let becomes_get = match status {
        303 => !next.method.eq_ignore_ascii_case("HEAD"),
        301 | 302 => next.method.eq_ignore_ascii_case("POST"),
        _ => false,
    };
    if becomes_get {
        next.method.clear();
        next.body.clear();
        remove_headers(&mut next, &["content-type", "content-encoding"]);
    }
    if from.origin() != to.origin() {
        remove_headers(&mut next, &["authorization", "cookie"]);
    }
    next.url = to.into();
    Ok(next)
}

fn remove_headers(request: &mut FetchRequest, removed: &[&str]) {
    request.headers.retain(|(name, _)| {
        !removed
            .iter()
            .any(|removed| name.eq_ignore_ascii_case(removed))
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_lead_only_to_websites_of_the_module() {
        let sites = ["*://*.example.org/*".parse().unwrap()];
        let request = FetchRequest::new("https://example.org/a/b")
            .method("POST")
            .headers([
                ("Authorization".to_owned(), "secret".to_owned()),
                ("X-Kept".to_owned(), "1".to_owned()),
            ])
            .body(vec![1]);
        let follow = |status, target| follow(&request, status, target, &sites);

        for refused in [
            "http://localhost:8080/",
            "//192.168.0.1/",
            "https://badexample.org/",
            "file:///etc/hosts",
        ] {
            let cause = follow(302, refused).unwrap_err();
            assert_eq!(cause.kind(), ErrorKind::PermissionDenied, "{refused}");
        }
        let near = follow(307, "c").unwrap();
        assert_eq!(near.url, "https://example.org/a/c");
        assert_eq!((&*near.method, near.headers.len()), ("POST", 2));
        let far = follow(302, "https://cdn.example.org/d").unwrap();
        assert_eq!((&*far.method, far.body.len()), ("", 0));
        assert_eq!(far.headers, [("X-Kept".to_owned(), "1".to_owned())]);
    }
}
