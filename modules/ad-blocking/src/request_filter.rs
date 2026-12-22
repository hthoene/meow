//! Decides about each request of web pages.

use std::sync::Arc;

use adblock::{Engine, request::Request as Query};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use meow_module_api::{
    network::{
        HeaderChange, Request, RequestAction, RequestFilter, ResourceKind, Response, ResponseAction,
    },
    pages::Resource,
};
use meow_module_lists::Sites;

pub(crate) struct Filter {
    engine: Arc<Engine>,
    allowed_sites: Arc<Sites>,
}

impl Filter {
    pub(crate) const fn new(engine: Arc<Engine>, allowed_sites: Arc<Sites>) -> Self {
        Self {
            engine,
            allowed_sites,
        }
    }

    fn is_exempt(&self, request: &Request<'_>) -> bool {
        let is_web = request.url.starts_with("http") || request.url.starts_with("ws");
        !is_web || page_host(request).is_some_and(|host| self.allowed_sites.contains(host))
    }
}

impl RequestFilter for Filter {
    fn on_request(&self, request: &Request<'_>) -> RequestAction {
        if self.is_exempt(request) {
            return RequestAction::Allow;
        }
        let Some(query) = query(request) else {
            return RequestAction::Allow;
        };
        let result = self.engine.check_network_request(&query);
        // A page the user opens is never blocked, only its address is cleaned.
        if result.should_block() && request.kind != ResourceKind::Document {
            let replacement = result.redirect.as_deref().and_then(decode);
            return replacement.map_or(RequestAction::Block, |file| {
                RequestAction::Respond(Arc::new(file))
            });
        }
        match result.rewritten_url {
            Some(url) if request.method == "GET" => RequestAction::Redirect(url),
            _ => RequestAction::Allow,
        }
    }

    fn wants_responses(&self) -> bool {
        true
    }

    fn on_response(&self, response: &Response<'_>) -> ResponseAction {
        let request = response.request;
        let is_page = matches!(request.kind, ResourceKind::Document | ResourceKind::Frame);
        if !is_page || self.is_exempt(request) {
            return ResponseAction::Allow;
        }
        let policy = query(request).and_then(|query| self.engine.get_csp_directives(&query));
        policy.map_or(ResponseAction::Allow, |value| {
            ResponseAction::ModifyHeaders(vec![HeaderChange::Append {
                name: "Content-Security-Policy".to_owned(),
                value,
            }])
        })
    }
}

/// Host of the page the user sees, which decides about exceptions.
fn page_host<'a>(request: &Request<'a>) -> Option<&'a str> {
    match request.kind {
        ResourceKind::Document => Some(request.host),
        _ => request.page_host.or(request.initiator_host),
    }
}

fn query(request: &Request<'_>) -> Option<Query> {
    let kind = kind_name(request.kind);
    if request.kind == ResourceKind::Document {
        // Rules for a page name the page itself.
        let (url, host) = (request.url, request.host);
        return Some(Query::new_preparsed(
            url,
            host,
            host,
            kind,
            false,
            request.method,
        ));
    }
    match (request.initiator, request.initiator_host) {
        (Some(_), Some(initiator)) if request.page_host == Some(initiator) => {
            Some(Query::new_preparsed(
                request.url,
                request.host,
                initiator,
                kind,
                request.third_party,
                request.method,
            ))
        }
        // For lists "third party" is relative to the frame, not to the page in the tab.
        (initiator, _) => Query::new(
            request.url,
            initiator.unwrap_or_default(),
            kind,
            request.method,
        )
        .ok(),
    }
}

/// Name of the kind in filter lists.
const fn kind_name(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Document => "document",
        ResourceKind::Frame => "subdocument",
        ResourceKind::Stylesheet => "stylesheet",
        ResourceKind::Script => "script",
        ResourceKind::Image => "image",
        ResourceKind::Font => "font",
        ResourceKind::Fetch => "xmlhttprequest",
        ResourceKind::Media => "media",
        ResourceKind::WebSocket => "websocket",
        ResourceKind::Ping => "ping",
        ResourceKind::Object => "object",
        _ => "other",
    }
}

/// Reads a replacement, which the rule engine returns as `data:<type>;base64,<content>`.
fn decode(address: &str) -> Option<Resource> {
    let (mime, content) = address.strip_prefix("data:")?.split_once(";base64,")?;
    let content = BASE64_STANDARD.decode(content).ok()?;
    Some(Resource::new(mime.to_owned(), content))
}
