use meow_module_api::{
    navigation::Threat,
    network::{HeaderChange, Headers},
    pages::PageScript,
};

use super::*;
use crate::modules::allowance::Kept;

struct NoHeaders;

impl Headers for NoHeaders {
    fn get(&self, _name: &str) -> Option<std::borrow::Cow<'_, str>> {
        None
    }
}

/// Does the same with every request, and panics without an action.
struct Fixed(Option<RequestAction>);

impl RequestFilter for Fixed {
    fn on_request(&self, _request: &Request<'_>) -> RequestAction {
        self.0.clone().unwrap()
    }
}

/// One module per entry, with its site access and filter.
fn hooks(modules: Vec<(&str, Option<RequestAction>)>) -> WebHooks {
    let hooks = WebHooks::default();
    for (index, (sites, action)) in modules.into_iter().enumerate() {
        hooks.add(
            index,
            index.to_string().into(),
            [sites.parse().unwrap()].as_slice().into(),
        );
        let filter = Arc::new(Fixed(action));
        hooks.update(index, |hooks| hooks.set_filter(Some(filter)));
    }
    hooks
}

fn decide(hooks: &WebHooks) -> RequestAction {
    let mut request = Request::new(
        "https://ads.example/x.js",
        "ads.example",
        ResourceKind::Script,
        &NoHeaders,
    );
    request.initiator = Some("https://news.example/");
    hooks.on_request(&request)
}

fn header(name: &str) -> HeaderChange {
    HeaderChange::Remove {
        name: name.to_owned(),
    }
}

#[test]
fn the_strongest_decision_of_all_modules_wins() {
    let change = |name| Some(RequestAction::ModifyHeaders(vec![header(name)]));
    let all = "<all_urls>";
    let decision = decide(&hooks(vec![(all, change("a")), (all, change("b"))]));
    let both = RequestAction::ModifyHeaders(vec![header("a"), header("b")]);
    assert_eq!(decision, both);

    let redirect = Some(RequestAction::Redirect(String::new()));
    let block = Some(RequestAction::Block);
    let decision = decide(&hooks(vec![
        (all, redirect),
        (all, block),
        (all, change("a")),
    ]));
    assert_eq!(decision, RequestAction::Block);
}

#[test]
fn a_module_decides_only_about_pages_it_has_access_to() {
    let block = || Some(RequestAction::Block);
    let foreign = hooks(vec![("https://ads.example/*", block())]);
    assert_eq!(decide(&foreign), RequestAction::Allow);
    let own = hooks(vec![("https://news.example/*", block())]);
    assert_eq!(decide(&own), RequestAction::Block);
}

#[test]
fn a_panicking_filter_does_not_stop_the_others() {
    let all = "<all_urls>";
    let hooks = hooks(vec![(all, None), (all, Some(RequestAction::Block))]);
    assert_eq!(decide(&hooks), RequestAction::Block);
    assert_eq!(decide(&hooks), RequestAction::Block);
}

#[test]
fn scripts_reach_only_the_pages_they_ask_for() {
    let hooks = WebHooks::default();
    hooks.add(0, "notes".into(), [UrlPattern::all()].as_slice().into());
    let script = PageScript::new("mark", ["*://*.example.com/*".parse().unwrap()])
        .excludes(["*://mail.example.com/*".parse().unwrap()])
        .style("p{color:red}")
        .script("1")
        .world(ScriptWorld::Page);
    hooks.update(0, |hooks| hooks.add_script(script, Kept::default(), true));

    let count = |url: &str, main_frame| {
        let mut document = Document::new(url, "", meow_module_api::tabs::TabId::from_raw(1));
        document.main_frame = main_frame;
        let additions = hooks.on_document(&document);
        (additions.styles.len(), additions.scripts.len())
    };
    assert_eq!(count("https://www.example.com/", true), (1, 1));
    assert_eq!(count("https://www.example.com/", false), (0, 0));
    assert_eq!(count("https://mail.example.com/", true), (0, 0));
    assert_eq!(count("https://example.org/", true), (0, 0));
    assert!(hooks.isolated_scripts().is_empty());
}

/// Warns about every page.
struct Alarm;

impl NavigationGuard for Alarm {
    fn check(&self, visit: &Visit<'_>) -> Option<Warning> {
        Some(Warning::new(visit.host, Threat::Harmful))
    }
}

#[test]
fn continuing_ends_the_warnings_about_one_website_for_a_while() {
    let hooks = hooks(vec![("<all_urls>", Some(RequestAction::Allow))]);
    let warns = |host: &str| {
        let url = format!("https://{host}/");
        hooks.on_navigation(&Visit::new(&url, host)).is_some()
    };
    assert!(!warns("bad.example"));
    hooks.update(0, |hooks| hooks.set_guard(Some(Arc::new(Alarm))));
    assert!(warns("bad.example"));

    hooks.continue_to("bad.example".to_owned(), None);
    assert!(!warns("bad.example"));
    assert!(warns("worse.example"));

    hooks.continue_to("bad.example".to_owned(), Some(Duration::ZERO));
    assert!(warns("bad.example"));
}

struct Notes;

impl DocumentViewer for Notes {
    fn view(&self, document: &Document<'_>) -> Option<View> {
        (document.mime == "text/plain").then(|| View::new("return null;"))
    }
}

/// Everything about local files goes through the viewer, so the other hooks of a module learn nothing.
#[test]
fn a_viewer_chooses_its_documents() {
    let hooks = WebHooks::default();
    assert!(!hooks.has_viewer());
    hooks.add(0, "notes".into(), [UrlPattern::all()].as_slice().into());
    hooks.update(0, |hooks| hooks.set_document_viewer(Some(Arc::new(Notes))));
    assert!(hooks.has_viewer());
    assert!(!hooks.changes_documents());
    let is_shown = |url: &str, mime| {
        let mut document = Document::new(url, "", meow_module_api::tabs::TabId::from_raw(1));
        document.mime = mime;
        hooks.view(&document).is_some()
    };
    assert!(is_shown("file:///home/a.txt", "text/plain"));
    assert!(is_shown("https://a.example/a.txt", "text/plain"));
    assert!(!is_shown("https://a.example/a.json", "application/json"));
}
