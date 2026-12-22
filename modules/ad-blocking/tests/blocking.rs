//! What users notice of the module, in a simulated browser.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests may fail like tests"
)]

mod support {
    pub(crate) mod browser;
}

use meow_module_api::{
    Event,
    network::{
        FetchResponse, FetchResult, Request, RequestAction, ResourceKind, Response, ResponseAction,
    },
    pages::Injection,
    tabs::{Navigation, NavigationId, TabId},
    ui::{CommandInvocation, PageMessage},
};
use support::browser::{ADS, Browser, EASYLIST, NoHeaders, host_of};

const AD: &str = "https://ads.example/a.js";
const TRACKER: &str = "https://tracker.example/t.js";

#[test]
fn ads_and_trackers_are_blocked_after_the_first_download() {
    let browser = Browser::new();

    assert!(browser.blocks("news.example", AD));
    assert!(browser.blocks("news.example", TRACKER));
    assert!(!browser.blocks("news.example", "https://news.example/app.js"));
}

#[test]
fn the_first_list_already_protects_while_others_load() {
    let mut browser = Browser::offline();
    let (id, _) = browser
        .fetches()
        .into_iter()
        .find(|(_, url)| url == EASYLIST)
        .unwrap();
    let response = FetchResponse::new(200u16).body(ADS);

    browser.deliver(&Event::FetchFinished(FetchResult::new(id, Ok(response))));

    assert!(browser.blocks("news.example", AD));
}

#[test]
fn ads_and_trackers_can_be_switched_off_separately_and_together() {
    let mut browser = Browser::new();

    browser.set("block-ads", false);
    assert!(!browser.blocks("news.example", AD));
    assert!(browser.blocks("news.example", TRACKER));

    browser.set("block-ads", true);
    browser.set("block-trackers", false);
    assert!(browser.blocks("news.example", AD));
    assert!(!browser.blocks("news.example", TRACKER));

    browser.set("enabled", false);
    assert!(browser.host.filter().is_none());
    assert!(browser.host.document_hook().is_none());
    assert!(browser.host.script("elements").is_none());

    browser.set("enabled", true);
    assert!(browser.blocks("news.example", AD));
}

#[test]
fn a_single_list_can_be_switched_off() {
    let mut browser = Browser::new();

    browser.set("list-easylist", false);

    assert!(!browser.blocks("news.example", AD));
    assert!(browser.blocks("news.example", TRACKER));
}

#[test]
fn nothing_is_blocked_on_an_allowed_website_not_even_in_frames() {
    let mut browser = Browser::new();
    browser.set(
        "allowed-sites",
        vec!["https://www.news.example/".to_owned()],
    );
    let in_frame = |page| browser.decide_in_frame(page, "video.example", AD, ResourceKind::Script);

    assert!(!browser.blocks("news.example", AD));
    assert!(!browser.blocks("sport.news.example", AD));
    assert_eq!(in_frame("news.example"), RequestAction::Allow);
    assert_eq!(in_frame("other.example"), RequestAction::Block);
    assert_eq!(browser.open("https://news.example/"), Injection::new());
    assert!(browser.blocks("other.example", AD));
}

#[test]
fn third_party_is_relative_to_the_frame() {
    let browser = Browser::new();
    let url = "https://frame.example/ad.js";

    let own = browser.decide_in_frame("news.example", "frame.example", url, ResourceKind::Script);

    assert_eq!(own, RequestAction::Block);
    assert!(!browser.blocks("news.example", url));
}

#[test]
fn a_page_is_opened_even_if_a_list_names_it_and_loses_tracking_codes() {
    let browser = Browser::new();
    let open =
        |url| browser.decide_in_frame("news.example", "news.example", url, ResourceKind::Document);

    assert_eq!(open("https://ads.example/"), RequestAction::Allow);
    assert_eq!(
        open("https://news.example/a?utm_source=x&page=2"),
        RequestAction::Redirect("https://news.example/a?page=2".to_owned())
    );
}

#[test]
fn content_policies_of_lists_are_added_to_pages() {
    let browser = Browser::new();
    let filter = browser.host.filter().unwrap();
    let decide = |url: &str, kind| {
        let request = Request::new(url, host_of(url), kind, &NoHeaders);
        filter.on_response(&Response::new(&request, 200, &NoHeaders))
    };

    assert!(filter.wants_responses());
    assert!(matches!(
        decide("https://news.example/", ResourceKind::Document),
        ResponseAction::ModifyHeaders(_)
    ));
    assert_eq!(
        decide("https://other.example/", ResourceKind::Document),
        ResponseAction::Allow
    );
    assert_eq!(
        decide("https://news.example/a.png", ResourceKind::Image),
        ResponseAction::Allow
    );
}

#[test]
fn a_broken_download_does_not_replace_a_good_list() {
    let html = || FetchResponse::new(200u16).body("<html>Log in</html>");
    let partial = || FetchResponse::new(200u16).body("||other.example^\n");
    let error = || FetchResponse::new(503u16).body(ADS);
    for broken in [html, partial, error] {
        let mut browser = Browser::new();
        browser.command(CommandInvocation::new("update-lists"));

        browser.answer(|_| broken());

        assert!(browser.blocks("news.example", AD));
        assert!(browser.restart().blocks("news.example", AD));
    }
}

#[test]
fn a_new_version_replaces_the_list() {
    let mut browser = Browser::new();
    browser.command(CommandInvocation::new("update-lists"));

    browser.answer(|_| FetchResponse::new(200u16).body(ADS.replace("ads.example", "new.example")));

    assert!(!browser.blocks("news.example", AD));
    assert!(browser.blocks("news.example", "https://new.example/a.js"));
}

#[test]
fn after_a_restart_the_stored_lists_work_without_any_connection() {
    let browser = Browser::new();
    let before = browser.fetches().len();

    let browser = browser.restart();

    assert!(browser.blocks("news.example", AD));
    // Only what never arrived is asked for again, here the two files with a fixed content.
    assert_eq!(browser.fetches().len(), before + 2);
}

#[test]
fn unchanged_lists_are_not_transferred_again() {
    let mut browser = Browser::offline();
    browser.answer(|_| {
        let etag = ("ETag".to_owned(), "\"1\"".to_owned());
        FetchResponse::new(200u16).body(ADS).headers([etag])
    });
    browser.command(CommandInvocation::new("update-lists"));

    browser.answer(|_| FetchResponse::new(304u16));

    assert!(browser.blocks("news.example", AD));
}

#[test]
fn failed_downloads_are_tried_again_until_blocking_is_switched_off() {
    let mut browser = Browser::new();
    // The two files with a fixed content were refused.
    assert_eq!(
        browser.last_call("timers.set"),
        "timers.set update 1800000 false"
    );

    browser.set("enabled", false);
    assert_eq!(browser.last_call("timers.clear"), "timers.clear update");
}

#[test]
fn own_rules_and_lists_are_used() {
    let mut browser = Browser::new();
    browser.set("custom-rules", vec!["||mine.example^".to_owned()]);
    assert!(browser.blocks("news.example", "https://mine.example/a.js"));

    let list = "https://lists.example/own.txt";
    let insecure = "http://lists.example/own.txt".to_owned();
    browser.set("custom-lists", vec![list.to_owned(), insecure]);
    assert_eq!(browser.fetches().last().unwrap().1, list);
    browser.answer(|_| FetchResponse::new(200u16).body("||theirs.example^"));

    assert!(browser.blocks("news.example", "https://theirs.example/a.js"));
}

#[test]
fn leftover_elements_are_hidden() {
    let mut browser = Browser::new();
    let hidden = |browser: &Browser, url| browser.open(url).styles.concat();

    let style = hidden(&browser, "https://news.example/");
    assert!(style.contains(".teaser{display:none!important}"));
    assert!(style.contains("div[data-ad]{display:none!important}"));
    assert!(!hidden(&browser, "https://other.example/").contains(".teaser"));

    browser.set("hide-elements", false);
    assert_eq!(hidden(&browser, "https://news.example/"), "");
    assert!(browser.host.script("elements").is_none());
}

#[test]
fn names_a_page_uses_get_the_styles_for_them() {
    let mut browser = Browser::new();
    let names = r#"{ "classes": ["banner", "text"], "ids": ["sidebar-ad"], "first": true }"#;
    let mut ask = |url: &str| {
        let message = PageMessage::new(TabId::from_raw(1), url, names).main_frame(true);
        browser.deliver(&Event::PageMessage(message));
        browser.last_call("pages.insert_style")
    };

    let style = ask("https://news.example/");
    assert!(style.contains(".banner{") && style.contains("#sidebar-ad{"));
    assert!(!style.contains(".text"));
    assert!(!ask("https://shop.example/").contains(".banner{"));
}

#[test]
fn a_website_can_be_allowed_from_the_page() {
    let mut browser = Browser::new();
    let tab = browser.host.add_tab("https://www.news.example/a");
    let toggle = || {
        CommandInvocation::new("toggle-site")
            .page_url("https://www.news.example/a".to_owned())
            .tab(tab)
    };

    browser.command(toggle());
    assert!(!browser.blocks("www.news.example", AD));
    assert!(
        browser
            .last_call("tabs.reload")
            .starts_with(&format!("tabs.reload {tab}"))
    );

    browser.command(toggle());
    assert!(browser.blocks("www.news.example", AD));
}

#[test]
fn the_button_shows_the_state_of_the_website_and_no_other_page() {
    let mut browser = Browser::new();
    let tab = browser.host.add_tab("meow://settings/");
    let look = |browser: &Browser| browser.last_call("ui.set_tab_command_state");
    let open = |browser: &mut Browser, url: &str| {
        let navigation = Navigation::new(NavigationId::from_raw(1), tab, url);
        browser.deliver(&Event::NavigationCommitted(navigation));
        look(browser)
    };

    let shown = open(&mut browser, "https://www.news.example/a");
    assert!(shown.contains("Ads are blocked") && shown.ends_with(" shield"));
    browser.set("allowed-sites", vec!["news.example".to_owned()]);
    let shown = open(&mut browser, "https://www.news.example/a");
    assert!(shown.contains("Ads are allowed") && shown.ends_with(" shield-off"));
    assert!(open(&mut browser, "meow://settings/").ends_with(" none"));
    browser.set("enabled", false);
    assert!(open(&mut browser, "https://www.news.example/a").ends_with(" none"));
}

#[test]
fn addresses_never_reach_the_log() {
    let mut browser = Browser::new();
    browser.set(
        "custom-lists",
        vec!["https://lists.example/own.txt".to_owned()],
    );
    browser.answer_all(404);
    browser.open("https://news.example/");

    let logs = browser.host.logs();

    assert!(!logs.is_empty());
    assert!(
        logs.iter()
            .all(|(_, text)| !text.contains("example") && !text.contains("://"))
    );
}
