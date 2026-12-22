//! A simulated browser in which the module runs.

use std::{borrow::Cow, sync::Arc};

use meow_module_ad_blocking::MODULE;
use meow_module_api::{
    Event, Grants, StartReason,
    event::SettingChange,
    host::ModuleRunner,
    network::{FetchId, FetchResponse, FetchResult, Headers, Request, RequestAction, ResourceKind},
    pages::{Document, Injection},
    settings::SettingValue,
    tabs::TabId,
    testing::TestHost,
    ui::CommandInvocation,
};

pub(crate) const EASYLIST: &str = "https://easylist.to/easylist/easylist.txt";
const EASYPRIVACY: &str = "https://easylist.to/easylist/easyprivacy.txt";
pub(crate) const ADS: &str = "[Adblock Plus 2.0]\n||ads.example^\n||frame.example/ad.js$~third-party\n\
    ##.banner\n###sidebar-ad\nshop.example#@#.banner\nnews.example##.teaser\n##div[data-ad]\n\
    news.example$csp=worker-src 'none'\n";
const TRACKERS: &str = "||tracker.example^\n$removeparam=utm_source\n";

pub(crate) struct NoHeaders;

impl Headers for NoHeaders {
    fn get(&self, _name: &str) -> Option<Cow<'_, str>> {
        None
    }
}

/// A browser in which the module runs.
pub(crate) struct Browser {
    pub(crate) host: Arc<TestHost>,
    module: ModuleRunner,
}

impl Browser {
    /// Starts for the first time and downloads the lists.
    pub(crate) fn new() -> Self {
        let mut browser = Self::offline();
        browser.answer_all(200);
        browser
    }

    /// Starts for the first time without answering any request.
    pub(crate) fn offline() -> Self {
        let host = TestHost::new();
        for setting in MODULE.manifest().contributes.settings {
            host.set_setting(&setting.key, setting.kind.default_value());
        }
        Self::start(Arc::new(host), &StartReason::Installed)
    }

    pub(crate) fn start(host: Arc<TestHost>, reason: &StartReason) -> Self {
        let manifest = MODULE.manifest();
        let grants = Grants::new(manifest.permissions.clone());
        let create = || MODULE.create();
        let module = ModuleRunner::start(manifest, create, host.clone(), grants, reason).unwrap();
        Self { host, module }
    }

    pub(crate) fn restart(self) -> Self {
        drop(self.module);
        Self::start(self.host, &StartReason::Normal)
    }

    pub(crate) fn deliver(&mut self, event: &Event) {
        self.module.deliver(event).unwrap();
    }

    pub(crate) fn set(&mut self, key: &str, value: impl Into<SettingValue>) {
        let value = value.into();
        self.host.set_setting(key, value.clone());
        self.deliver(&Event::SettingChanged(SettingChange::new(key, value)));
    }

    pub(crate) fn command(&mut self, command: CommandInvocation) {
        self.deliver(&Event::CommandInvoked(command));
    }

    /// Numbers and addresses of all requests so far.
    pub(crate) fn fetches(&self) -> Vec<(FetchId, String)> {
        let calls = self.host.calls();
        let fetches = calls.iter().filter_map(|call| {
            let (id, url) = call.strip_prefix("http.fetch ")?.split_once(' ')?;
            Some((FetchId::from_raw(id.parse().ok()?), url.to_owned()))
        });
        fetches.collect()
    }

    /// Answers all requests. Unknown lists get a rule without effect.
    pub(crate) fn answer_all(&mut self, status: u16) {
        self.answer(|url| {
            let body = match url {
                EASYLIST => ADS,
                EASYPRIVACY => TRACKERS,
                _ => "||unused.example^\n",
            };
            FetchResponse::new(status).body(body)
        });
    }

    pub(crate) fn answer(&mut self, response: impl Fn(&str) -> FetchResponse) {
        for (id, url) in self.fetches() {
            let result = FetchResult::new(id, Ok(response(&url)));
            self.deliver(&Event::FetchFinished(result));
        }
    }

    pub(crate) fn decide(&self, page: &str, url: &str) -> RequestAction {
        self.decide_in_frame(page, page, url, ResourceKind::Script)
    }

    pub(crate) fn decide_in_frame(
        &self,
        page: &str,
        frame: &str,
        url: &str,
        kind: ResourceKind,
    ) -> RequestAction {
        let Some(filter) = self.host.filter() else {
            return RequestAction::Allow;
        };
        let initiator = format!("https://{frame}/");
        let mut request = Request::new(url, host_of(url), kind, &NoHeaders);
        request.page_host = Some(page);
        request.initiator = Some(&initiator);
        request.initiator_host = Some(frame);
        request.third_party = page != request.host;
        filter.on_request(&request)
    }

    pub(crate) fn blocks(&self, page: &str, url: &str) -> bool {
        self.decide(page, url) == RequestAction::Block
    }

    pub(crate) fn open(&self, url: &str) -> Injection {
        let hook = self.host.document_hook().unwrap();
        hook.on_document(&Document::new(url, host_of(url), TabId::from_raw(1)))
    }

    pub(crate) fn last_call(&self, start: &str) -> String {
        let calls = self.host.calls();
        let call = calls.iter().rev().find(|call| call.starts_with(start));
        call.cloned()
            .unwrap_or_else(|| panic!("there was no {start}"))
    }
}

pub(crate) fn host_of(url: &str) -> &str {
    url.split('/').nth(2).unwrap()
}
