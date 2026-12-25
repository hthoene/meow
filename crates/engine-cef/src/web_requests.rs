//! Shows the requests of web pages to the modules and applies their decisions.
//!
//! All of this runs on the IO thread of the main process, once per request.

use std::{
    borrow::Cow,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use cef::{
    Browser, Callback, CefString, CefStringMultimap, Frame, ImplBrowser, ImplFrame, ImplRequest,
    ImplResourceRequestHandler, ImplResponse, Request, ResourceHandler, ResourceRequestHandler,
    ResourceType, Response, ResponseFilter, ReturnValue, WrapResourceRequestHandler, rc::Rc,
    wrap_resource_request_handler,
};
use meow_core::{host_of, is_third_party};
use meow_module_api::{
    network::{self as api, HeaderChange, Headers, RequestAction, ResourceKind, ResponseAction},
    pages::Resource,
    tabs::TabId,
};
use tracing::error;

use crate::{
    answer::Answer, client::Role, crash, hooks::Hooks, page_scheme, response_filter,
    second_storage, xml_text,
};

/// Returns none if no module cares about the request, which is then not slowed down at all. `shows_page` is
/// false for downloads and for everything outside of tabs.
pub(crate) fn handler(
    hooks: &Hooks,
    role: Role,
    browser: Option<&Browser>,
    frame: Option<&Frame>,
    request: &Request,
    initiator: Option<&CefString>,
    shows_page: bool,
) -> Option<ResourceRequestHandler> {
    let initiator = initiator.map_or_default(CefString::to_string);
    let address = CefString::from(&request.url()).to_string();
    let answer_with = |resource| {
        let answer = Arc::new(Mutex::new(Some(resource)));
        Some(Filter::new(hooks.clone(), None, false, answer))
    };
    if page_scheme::is_own_address(&address) {
        let answer = page_scheme::answer(hooks, role, frame, request, &address, &initiator)?;
        return answer_with(answer);
    }
    if role == Role::Chrome && second_storage::is_empty_page(&address) {
        return answer_with(Arc::new(Resource::new("text/html", b"".as_slice())));
    }
    if let Some(handler) = crash::handler(role, request) {
        return Some(handler);
    }
    let shows_websites = matches!(role, Role::Tab(_) | Role::Chrome);
    if !shows_websites {
        return None;
    }
    let used = hooks.get()?;
    let is_guarded = opens_page(request) && used.guards_navigation();
    let is_viewed =
        shows_page && used.has_viewer() && request.resource_type() == ResourceType::MAIN_FRAME;
    if !is_guarded && !is_viewed && !used.filters_requests() {
        return None;
    }
    let source = Source::new(role, browser, frame, request, &initiator);
    Some(Filter::new(
        hooks.clone(),
        Some(Arc::new(source)),
        is_viewed,
        Arc::default(),
    ))
}

/// Handles a request without a browser. Only those of workers have an origin, own ones have none.
pub(crate) fn worker_handler(
    hooks: &Hooks,
    frame: Option<&Frame>,
    request: &Request,
    initiator: Option<&CefString>,
) -> Option<ResourceRequestHandler> {
    let initiator = initiator.filter(|origin| !host_of(&origin.to_string()).is_empty())?;
    let initiator = Some(initiator);
    handler(hooks, Role::Chrome, None, frame, request, initiator, false)
}

/// Where a request comes from. That stays the same when it is redirected.
struct Source {
    kind: ResourceKind,
    initiator: Option<String>,
    page_host: String,
    tab: Option<TabId>,
}

impl Source {
    fn new(
        role: Role,
        browser: Option<&Browser>,
        frame: Option<&Frame>,
        request: &Request,
        origin: &str,
    ) -> Self {
        let kind = kind(request.resource_type());
        let address = |frame: Option<Frame>| {
            frame.map_or_default(|frame| CefString::from(&frame.url()).to_string())
        };
        let document = if kind == ResourceKind::Frame {
            address(frame.and_then(ImplFrame::parent))
        } else {
            address(frame.cloned())
        };
        // Right after a page replaced another one, its frame can still have the old address here. The
        // origin is always right, but it is `null` for documents without one of their own.
        let has_origin = !host_of(origin).is_empty();
        let initiator = if has_origin && host_of(&document) != host_of(origin) {
            format!("{origin}/")
        } else {
            document
        };
        let belongs_to_page =
            frame.is_none_or(|frame| frame.is_main() != 0) || kind == ResourceKind::Document;
        let page_host = if belongs_to_page {
            host_of(&initiator).to_owned()
        } else {
            let main = address(browser.and_then(ImplBrowser::main_frame));
            host_of(&main).to_owned()
        };
        Self {
            kind,
            initiator: Some(initiator).filter(|initiator| !host_of(initiator).is_empty()),
            page_host,
            tab: match role {
                Role::Tab(tab) => Some(TabId::from_raw(tab.0.into())),
                _ => None,
            },
        }
    }

    /// Passes the request on in the form modules know.
    fn describe<T>(&self, request: &Request, use_it: impl FnOnce(&api::Request<'_>) -> T) -> T {
        let address = CefString::from(&request.url()).to_string();
        let method = CefString::from(&request.method()).to_string();
        let headers = RequestHeaders(request);
        let host = host_of(&address);
        let mut described = api::Request::new(&address, host, self.kind, &headers);
        described.method = &method;
        described.initiator = self.initiator.as_deref();
        described.initiator_host = self.initiator.as_deref().map(host_of);
        described.page_host = if self.kind == ResourceKind::Document {
            Some(host)
        } else {
            Some(&*self.page_host).filter(|host| !host.is_empty())
        };
        described.third_party = described
            .page_host
            .is_some_and(|page_host| is_third_party(host, page_host));
        described.tab = self.tab;
        use_it(&described)
    }
}

fn kind(kind: ResourceType) -> ResourceKind {
    match kind {
        ResourceType::MAIN_FRAME | ResourceType::NAVIGATION_PRELOAD_MAIN_FRAME => {
            ResourceKind::Document
        }
        ResourceType::SUB_FRAME | ResourceType::NAVIGATION_PRELOAD_SUB_FRAME => ResourceKind::Frame,
        ResourceType::STYLESHEET => ResourceKind::Stylesheet,
        ResourceType::SCRIPT
        | ResourceType::WORKER
        | ResourceType::SHARED_WORKER
        | ResourceType::SERVICE_WORKER => ResourceKind::Script,
        ResourceType::IMAGE | ResourceType::FAVICON => ResourceKind::Image,
        ResourceType::FONT_RESOURCE => ResourceKind::Font,
        ResourceType::XHR => ResourceKind::Fetch,
        ResourceType::MEDIA => ResourceKind::Media,
        ResourceType::PING | ResourceType::CSP_REPORT => ResourceKind::Ping,
        ResourceType::OBJECT | ResourceType::PLUGIN_RESOURCE => ResourceKind::Object,
        _ => ResourceKind::Other,
    }
}

/// Whether a page in a tab or frame loads, which includes pages that Chromium loads in advance.
fn opens_page(request: &Request) -> bool {
    matches!(
        kind(request.resource_type()),
        ResourceKind::Document | ResourceKind::Frame
    ) || request.resource_type() == ResourceType::PREFETCH
}

struct RequestHeaders<'a>(&'a Request);

impl Headers for RequestHeaders<'_> {
    fn get(&self, name: &str) -> Option<Cow<'_, str>> {
        let value = self.0.header_by_name(Some(&CefString::from(name)));
        present(CefString::from(&value).to_string())
    }
}

struct ResponseHeaders<'a>(&'a Response);

impl Headers for ResponseHeaders<'_> {
    fn get(&self, name: &str) -> Option<Cow<'_, str>> {
        let value = self.0.header_by_name(Some(&CefString::from(name)));
        present(CefString::from(&value).to_string())
    }
}

fn present<'a>(value: String) -> Option<Cow<'a, str>> {
    (!value.is_empty()).then_some(Cow::Owned(value))
}

fn change_headers(request: &Request, changes: Vec<HeaderChange>) {
    for change in changes {
        match change {
            HeaderChange::Set { name, value } => {
                let (name, value) = (CefString::from(&*name), CefString::from(&*value));
                request.set_header_by_name(Some(&name), Some(&value), 1);
            }
            HeaderChange::Append { name, value } => {
                let name = CefString::from(&*name);
                let present = CefString::from(&request.header_by_name(Some(&name))).to_string();
                let value = if present.is_empty() {
                    value
                } else {
                    format!("{present}, {value}")
                };
                let value = CefString::from(&*value);
                request.set_header_by_name(Some(&name), Some(&value), 1);
            }
            HeaderChange::Remove { name } => {
                let mut headers = CefStringMultimap::new();
                request.header_map(Some(&mut headers));
                let mut kept = CefStringMultimap::new();
                for (known, values) in headers {
                    if !known.eq_ignore_ascii_case(&name) {
                        for value in values {
                            kept.append(&known, &value);
                        }
                    }
                }
                request.set_header_map(Some(&mut kept));
            }
            _ => {}
        }
    }
}

wrap_resource_request_handler! {
    struct Filter {
        hooks: Hooks,
        // None for requests that Meow answers itself.
        source: Option<Arc<Source>>,
        // A module may want to show the page in its own way.
        is_viewed: bool,
        answer: Arc<Mutex<Option<Arc<Resource>>>>,
    }

    impl ResourceRequestHandler {
        /// Is called again for the new address after a redirect.
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let (Some(source), Some(hooks), Some(request)) = (&self.source, self.hooks.get(), request) else {
                return ReturnValue::CONTINUE;
            };
            // Chromium asks about pages that it loads in advance only when they open.
            if opens_page(request) {
                let address = CefString::from(&request.url()).to_string();
                let is_main = source.kind != ResourceKind::Frame;
                if self.hooks.warning(&address, is_main).is_some() {
                    return ReturnValue::CANCEL;
                }
            }
            match source.describe(request, |request| hooks.on_request(request)) {
                RequestAction::Block => return ReturnValue::CANCEL,
                RequestAction::Respond(resource) => {
                    let mut answer = self.answer.lock().unwrap_or_else(PoisonError::into_inner);
                    *answer = Some(resource);
                }
                RequestAction::Redirect(address) => {
                    request.set_url(Some(&CefString::from(&*address)));
                }
                RequestAction::ModifyHeaders(changes) => change_headers(request, changes),
                _ => {}
            }
            ReturnValue::CONTINUE
        }

        fn resource_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let resource = self.answer.lock().unwrap_or_else(PoisonError::into_inner).take()?;
            let origin = self.source.as_ref().and_then(|source| source.initiator.as_deref());
            Some(Answer::create(200, resource, origin, None, Arc::default()))
        }

        fn resource_response_filter(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            response: Option<&mut Response>,
        ) -> Option<ResponseFilter> {
            let (source, request, response) = (self.source.as_ref()?, request?, response?);
            let hooks = self.hooks.get()?;
            let view = || {
                let address = CefString::from(&request.url()).to_string();
                let tab = source.tab.filter(|_| self.is_viewed)?;
                xml_text::filter(&self.hooks, tab, &address, response)
            };
            if !hooks.filters_responses() {
                return view();
            }
            let status = u16::try_from(response.status()).unwrap_or_default();
            let action = source.describe(request, |request| {
                hooks.on_response(&api::Response::new(request, status, &ResponseHeaders(response)))
            });
            match action {
                ResponseAction::Block => Some(response_filter::discard()),
                ResponseAction::ModifyHeaders(changes) => {
                    let policies = policies(changes);
                    let is_page = CefString::from(&response.mime_type()).to_string() == "text/html";
                    response_filter::add_policies(&policies).filter(|_| is_page)
                }
                _ => view(),
            }
        }
    }
}

/// The content security policies that are added. CEF offers no way to change other headers.
fn policies(changes: Vec<HeaderChange>) -> Vec<String> {
    static IS_REPORTED: AtomicBool = AtomicBool::new(false);
    let policy = |change| match change {
        HeaderChange::Append { name, value }
            if name.eq_ignore_ascii_case("Content-Security-Policy") =>
        {
            Some(value)
        }
        _ => {
            if !IS_REPORTED.swap(true, Ordering::Relaxed) {
                error!("a module changes headers of responses, which is not supported here");
            }
            None
        }
    };
    changes.into_iter().filter_map(policy).collect()
}
