//! Requests of web pages, and own requests.
//!
//! There are two ways to influence the requests of web pages:
//!
//! - A [`RequestFilter`] is called for every request, on the network thread and with borrowed data. This is
//!   the fast path for modules built into Meow.
//! - [`Rule`]s are data. The browser matches them itself, so an external add-on filters at full speed
//!   without being called.

use std::{borrow::Cow, sync::Arc};

use crate::{
    error::{Error, Result},
    navigation::NavigationGuard,
    pages::Resource,
    tabs::TabId,
};

names! {
    /// What a request is for.
    #[derive(Default)]
    pub enum ResourceKind {
        /// The page in a tab.
        Document = "document",
        /// The page in a frame.
        Frame = "frame",
        /// A style sheet.
        Stylesheet = "stylesheet",
        /// A script.
        Script = "script",
        /// An image or icon.
        Image = "image",
        /// A font.
        Font = "font",
        /// Data requested by a script.
        Fetch = "fetch",
        /// Sound or video.
        Media = "media",
        /// A WebSocket connection.
        WebSocket = "websocket",
        /// A beacon or link ping.
        Ping = "ping",
        /// Content of a plugin element.
        Object = "object",
        /// Anything else.
        #[default]
        Other = "other",
    }
}

/// Access to HTTP headers without copying all of them.
pub trait Headers {
    /// Value of the header `name`, compared without regard to case.
    fn get(&self, name: &str) -> Option<Cow<'_, str>>;
}

/// A request that is about to be sent. Borrowed from the browser, nothing is copied.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Request<'a> {
    /// Full address.
    pub url: &'a str,
    /// Host of [`Self::url`], in lower case.
    pub host: &'a str,
    /// Upper-case HTTP method.
    pub method: &'a str,
    /// What it is for.
    pub kind: ResourceKind,
    /// Address of the document that caused it.
    pub initiator: Option<&'a str>,
    /// Host of [`Self::initiator`], in lower case.
    pub initiator_host: Option<&'a str>,
    /// Host of the page in the tab, in lower case. It differs from [`Self::initiator_host`] for requests of
    /// frames. For [`ResourceKind::Document`] it is the page that is about to load.
    pub page_host: Option<&'a str>,
    /// It goes to another site (registrable domain) than the page in the tab.
    pub third_party: bool,
    /// Tab it belongs to, if any.
    pub tab: Option<TabId>,
    /// It belongs to a private window.
    pub private: bool,
    /// Headers as far as they are known at this point.
    pub headers: &'a dyn Headers,
}

redacted_debug!(Request<'_>);

impl<'a> Request<'a> {
    /// Describes a request. The remaining fields start empty and are set directly.
    pub fn new(url: &'a str, host: &'a str, kind: ResourceKind, headers: &'a dyn Headers) -> Self {
        Self {
            url,
            host,
            method: "GET",
            kind,
            initiator: None,
            initiator_host: None,
            page_host: None,
            third_party: false,
            tab: None,
            private: false,
            headers,
        }
    }
}

/// The head of a response. Its body has not been read yet.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Response<'a> {
    /// The request it answers.
    pub request: &'a Request<'a>,
    /// HTTP status.
    pub status: u16,
    /// Headers of the response.
    pub headers: &'a dyn Headers,
}

redacted_debug!(Response<'_>);

impl<'a> Response<'a> {
    /// Describes the head of a response.
    pub fn new(request: &'a Request<'a>, status: u16, headers: &'a dyn Headers) -> Self {
        Self {
            request,
            status,
            headers,
        }
    }
}

/// Changes one HTTP header.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum HeaderChange {
    /// Replaces all values of the header.
    Set {
        /// Header name.
        name: String,
        /// New value.
        value: String,
    },
    /// Adds a value and keeps the existing ones.
    Append {
        /// Header name.
        name: String,
        /// Additional value.
        value: String,
    },
    /// Removes the header.
    Remove {
        /// Header name.
        name: String,
    },
}

redacted_debug!(HeaderChange);

/// What happens to a request.
///
/// If several modules decide differently, the first of this order wins: `Block`, `Respond`, `Redirect`,
/// `ModifyHeaders`, `Allow`. Header changes of all modules are applied together.
#[derive(Clone, Default, PartialEq)]
#[non_exhaustive]
pub enum RequestAction {
    /// Send it unchanged.
    #[default]
    Allow,
    /// Do not send it. The page sees a failed request.
    Block,
    /// Load another address instead.
    Redirect(String),
    /// Answer it with this content instead of asking the server. The page may read the answer even if it asked
    /// another site.
    Respond(Arc<Resource>),
    /// Send it with other headers.
    ModifyHeaders(Vec<HeaderChange>),
}

redacted_debug!(RequestAction);

/// What happens to a response.
#[derive(Clone, Default, PartialEq)]
#[non_exhaustive]
pub enum ResponseAction {
    /// Use it unchanged.
    #[default]
    Allow,
    /// Discard it. The page sees a failed request.
    Block,
    /// Use it with other headers.
    ModifyHeaders(Vec<HeaderChange>),
}

redacted_debug!(ResponseAction);

/// Decides about every request, in place, at the speed of a function call.
///
/// The browser calls it on its network threads, several at a time, and each call delays a request. An
/// implementation must therefore not lock, wait or do I/O, and should not allocate for allowed requests.
/// Swap a rebuilt filter in with [`Network::set_filter`] instead of changing it behind a lock.
///
/// Only modules built into Meow can use it. External add-ons use [`Network::set_rules`].
pub trait RequestFilter: Send + Sync {
    /// Decides about a request before it is sent.
    fn on_request(&self, request: &Request<'_>) -> RequestAction;

    /// Whether [`Self::on_response`] is wanted. Asked once, when the filter is set.
    fn wants_responses(&self) -> bool {
        false
    }

    /// Decides about a response before the page sees it.
    fn on_response(&self, response: &Response<'_>) -> ResponseAction {
        let _ = response;
        ResponseAction::Allow
    }
}

record! {
    /// Selects requests. All given criteria must apply, and an empty list applies to everything.
    #[derive(Default)]
    pub struct RuleCondition {
        ;
        /// Filter for the address: `||example.com^` for a domain with its subdomains, `|` for start and end,
        /// `*` for anything, `^` for a separator. Empty matches every address.
        url: String,
        /// Kinds of requests. Empty means every kind except [`ResourceKind::Document`].
        kinds: Vec<ResourceKind>,
        /// Kinds of requests that are left out.
        excluded_kinds: Vec<ResourceKind>,
        /// Domains of the requesting page, each with its subdomains.
        initiators: Vec<String>,
        /// Domains of the requesting page that are left out.
        excluded_initiators: Vec<String>,
        /// Upper-case HTTP methods.
        methods: Vec<String>,
        /// Only requests to other sites, or only to the same one.
        third_party: Option<bool>,
        /// Compare the address with regard to case.
        case_sensitive: bool,
    }
}

/// What a [`Rule`] does.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuleAction {
    /// Do not send the request.
    Block,
    /// Send it, even if another rule of the same module with the same or lower priority blocks it.
    Allow,
    /// Send it over HTTPS.
    UpgradeScheme,
    /// Load another address instead.
    Redirect(String),
    /// Change headers of the request.
    RequestHeaders(Vec<HeaderChange>),
    /// Change headers of the response.
    ResponseHeaders(Vec<HeaderChange>),
}

redacted_debug!(RuleAction);

record! {
    /// A filter rule the browser applies on its own.
    pub struct Rule {
        /// What the rule applies to.
        condition: RuleCondition,
        /// What it does.
        action: RuleAction,
        ;
        /// The matching rule with the highest priority wins. With equal priority, `Allow` wins, then `Block`.
        priority: u32,
    }
}

/// Influences the requests of web pages. Needs [`Permission::Network`](crate::Permission::Network).
///
/// Applies only to requests of pages the module has site access to, see
/// [`Manifest::sites`](crate::Manifest::sites).
pub trait Network {
    /// Sets or removes the module's filter. Requests already being decided still use the previous one.
    fn set_filter(&self, filter: Option<Arc<dyn RequestFilter>>) -> Result<()>;

    /// Sets the rules called `set`, replacing earlier ones of that name. An empty list removes them.
    fn set_rules(&self, set: &str, rules: Vec<Rule>) -> Result<()>;

    /// Sets or removes what warns the user before a page opens.
    fn set_navigation_guard(&self, guard: Option<Arc<dyn NavigationGuard>>) -> Result<()> {
        let _ = guard;
        Err(Error::unsupported("warning before a page opens"))
    }
}

id! {
    /// An own request sent with [`Http::fetch`].
    pub struct FetchId;
}

record! {
    /// An own request.
    pub struct FetchRequest {
        /// Address.
        url: String,
        ;
        /// HTTP method, `GET` if empty.
        method: String,
        /// Request headers.
        headers: Vec<(String, String)>,
        /// Request body.
        body: Vec<u8>,
        /// Abort when the response is larger, in bytes. The browser has its own upper limit.
        max_size: Option<u64>,
    }
}

record! {
    /// Response to an own request.
    pub struct FetchResponse {
        /// HTTP status.
        status: u16,
        ;
        /// Final address after redirects.
        url: String,
        /// Response headers.
        headers: Vec<(String, String)>,
        /// Complete body.
        body: Vec<u8>,
    }
}

/// Sends own requests. Needs [`Permission::Fetch`](crate::Permission::Fetch).
///
/// They carry no cookies or logins of the user, and go only to addresses the module has site access to.
pub trait Http {
    /// Sends a request. The result arrives as [`Event::FetchFinished`](crate::Event::FetchFinished).
    fn fetch(&self, request: FetchRequest) -> Result<FetchId>;

    /// Cancels a request. It then finishes with [`ErrorKind::Interrupted`](crate::ErrorKind::Interrupted).
    fn cancel(&self, request: FetchId) -> Result<()>;
}

/// Outcome of a [`Http::fetch`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct FetchResult {
    /// The request.
    pub id: FetchId,
    /// The response, whatever its HTTP status, or why there is none.
    pub outcome: Result<FetchResponse, Error>,
}

impl FetchResult {
    /// Reports an outcome.
    pub fn new(id: FetchId, outcome: Result<FetchResponse, Error>) -> Self {
        Self { id, outcome }
    }
}
