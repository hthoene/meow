//! What users notice of the module, in a simulated browser.
#![expect(clippy::unwrap_used, reason = "helpers of tests may fail like tests")]

use std::{sync::Arc, time::Duration};

use meow_module_api::{
    Event, Grants, StartReason,
    event::SettingChange,
    host::ModuleRunner,
    navigation::{Threat, Visit, Warning},
    network::{FetchId, FetchResponse, FetchResult},
    settings::SettingValue,
    testing::TestHost,
};
use meow_module_dangerous_websites::MODULE;

const PHISHING: &str = "bank-login.pages.dev\nshop.example\n";
const PERSONAL: &str = "# Title\nparcel-fee.example\n";
const HARMFUL: &str = "# Title\nmalware.example\nold.example\n";
const NOTHING: &str = "unused.example\n";

struct Browser {
    host: Arc<TestHost>,
    module: ModuleRunner,
    answered: usize,
}

impl Browser {
    /// Starts for the first time without answering any request.
    fn offline() -> Self {
        let host = TestHost::new();
        for setting in MODULE.manifest().contributes.settings {
            host.set_setting(&setting.key, setting.kind.default_value());
        }
        Self::start(Arc::new(host), &StartReason::Installed)
    }

    /// Starts for the first time and downloads the lists.
    fn new() -> Self {
        let mut browser = Self::offline();
        browser.answer(200, HARMFUL);
        browser
    }

    fn start(host: Arc<TestHost>, reason: &StartReason) -> Self {
        let manifest = MODULE.manifest();
        let grants = Grants::new(manifest.permissions.clone());
        let create = || MODULE.create();
        let module = ModuleRunner::start(manifest, create, host.clone(), grants, reason).unwrap();
        let answered = host.calls().len();
        let mut browser = Self {
            host,
            module,
            answered,
        };
        if *reason == StartReason::Installed {
            browser.answered = 0;
        }
        browser
    }

    fn restart(self) -> Self {
        drop(self.module);
        Self::start(self.host, &StartReason::Normal)
    }

    fn set(&mut self, key: &str, value: impl Into<SettingValue>) {
        let value = value.into();
        self.host.set_setting(key, value.clone());
        self.deliver(&Event::SettingChanged(SettingChange::new(key, value)));
    }

    fn deliver(&mut self, event: &Event) {
        self.module.deliver(event).unwrap();
    }

    /// Answers all requests since the last answer and returns their addresses.
    fn answer(&mut self, status: u16, harmful: &str) -> Vec<String> {
        let calls = self.host.calls();
        let new = calls.iter().skip(self.answered);
        let fetches = new.filter_map(|call| {
            let (id, url) = call.strip_prefix("http.fetch ")?.split_once(' ')?;
            Some((FetchId::from_raw(id.parse().ok()?), url.to_owned()))
        });
        let fetches: Vec<_> = fetches.collect();
        self.answered = calls.len();
        for (id, url) in &fetches {
            let body = if url.contains("destroylist") {
                PHISHING
            } else if url.contains("phishing.army") {
                PERSONAL
            } else if url.contains("hagezi") {
                harmful
            } else {
                NOTHING
            };
            let response = FetchResponse::new(status).body(body);
            self.deliver(&Event::FetchFinished(FetchResult::new(*id, Ok(response))));
        }
        fetches.into_iter().map(|(_, url)| url).collect()
    }

    fn open(&self, host: &str) -> Option<Warning> {
        let url = format!("https://{host}/");
        self.host.navigation_guard()?.check(&Visit::new(&url, host))
    }

    fn warns(&self, host: &str) -> bool {
        self.open(host).is_some()
    }
}

#[test]
fn listed_websites_lead_to_a_warning_with_the_reason() {
    let browser = Browser::new();

    let warning = browser.open("www.bank-login.pages.dev").unwrap();

    assert_eq!(warning.site, "bank-login.pages.dev");
    assert_eq!(warning.threat, Threat::Phishing);
    assert_eq!(warning.source, "Destroylist");
    assert_eq!(warning.continue_for, None);
    assert_eq!(
        browser.open("malware.example").unwrap().threat,
        Threat::Harmful
    );
    assert!(!browser.warns("shop.example"));
    assert!(!browser.warns("news.pages.dev"));
}

#[test]
fn the_last_good_lists_work_without_a_connection() {
    let mut browser = Browser::new();
    browser.deliver(&Event::TimerFired("update".to_owned()));
    let mut browser = browser.restart();

    assert_eq!(browser.answer(200, HARMFUL), Vec::<String>::new());
    assert!(browser.warns("bank-login.pages.dev"));
    assert!(browser.warns("malware.example"));
}

#[test]
fn failed_and_broken_downloads_are_not_used_and_tried_again() {
    let mut browser = Browser::offline();
    browser.answer(200, "<!doctype html>Log in");

    assert!(browser.warns("bank-login.pages.dev"));
    assert!(!browser.warns("malware.example"));

    browser.deliver(&Event::TimerFired("update".to_owned()));
    let repeated = browser.answer(200, HARMFUL);

    assert_eq!(repeated.len(), 1);
    assert!(browser.warns("malware.example"));
}

#[test]
fn lists_can_be_chosen_and_switched_off() {
    let mut browser = Browser::new();

    browser.set("list-phishing-army", true);
    assert_eq!(browser.answer(200, HARMFUL).len(), 1);
    assert!(browser.warns("parcel-fee.example"));

    browser.set("list-destroylist", false);
    assert!(!browser.warns("bank-login.pages.dev"));
    assert!(browser.warns("malware.example"));

    browser.set("list-hagezi", "medium");
    let loaded = browser.answer(200, "large.example\n");
    assert_eq!(loaded.len(), 1);
    assert!(browser.warns("large.example"));

    browser.set("enabled", false);
    assert!(browser.host.navigation_guard().is_none());

    browser.set("enabled", true);
    assert!(browser.warns("large.example"));
}

#[test]
fn own_lists_need_an_encrypted_connection() {
    let mut browser = Browser::new();
    let lists = ["http://a.example/list", "https://b.example/list"];

    browser.set("custom-lists", lists.map(str::to_owned).to_vec());

    assert_eq!(browser.answer(200, HARMFUL), ["https://b.example/list"]);
    let warning = browser.open("unused.example").unwrap();
    assert_eq!(warning.source, "");
}

#[test]
fn exceptions_and_the_time_to_continue_apply_at_once() {
    let mut browser = Browser::new();

    browser.set("allowed-sites", vec!["malware.example".to_owned()]);
    browser.set("continue-for", "one-hour");

    assert!(!browser.warns("www.malware.example"));
    let warning = browser.open("bank-login.pages.dev").unwrap();
    assert_eq!(warning.continue_for, Some(Duration::from_hours(1)));
}
