use std::borrow::Cow;

use meow_module_api::network::{Headers, RuleCondition};

use super::*;

struct NoHeaders;

impl Headers for NoHeaders {
    fn get(&self, _name: &str) -> Option<Cow<'_, str>> {
        None
    }
}

fn matches(filter: &str, address: &str) -> bool {
    AddressFilter::new(filter, false).matches(&RequestAddress::new(address))
}

#[test]
fn filters_select_addresses() {
    let address = "https://cdn.Ads.example:8080/banner/top.js?id=1#part";
    for filter in [
        "",
        "banner",
        "||ads.example^",
        "||cdn.ads.example:8080/",
        "||example^",
        "|https://cdn.",
        "/banner/*.js",
        "||ads.example^*id=1|",
        "id=1^|",
        "TOP.js^",
    ] {
        assert!(matches(filter, address), "{filter}");
    }
    for filter in [
        "||ds.example^",
        "||ads.exam^",
        "|cdn.ads",
        "banner|",
        "part",
        "top*banner",
        "||banner",
        "ads^example",
    ] {
        assert!(!matches(filter, address), "{filter}");
    }
    let exact = AddressFilter::new("TOP.js", true);
    assert!(!exact.matches(&RequestAddress::new(address)));
}

fn rule(url: &str, action: RuleAction) -> Rule {
    Rule::new(RuleCondition::new().url(url), action)
}

fn decide(rules: Vec<Rule>, url: &str, change: impl FnOnce(&mut Request<'_>)) -> RequestAction {
    let host = crate::host_of(url);
    let mut request = Request::new(url, host, ResourceKind::Script, &NoHeaders);
    request.initiator_host = Some("www.news.example");
    change(&mut request);
    let mut all = Rules::default();
    all.set("test", RuleSet::new(rules, Kept::default()).unwrap());
    all.on_request(&request, &RequestAddress::new(url))
}

#[test]
fn the_rule_with_the_highest_rank_wins() {
    let url = "http://ads.example/x.js";
    let block = rule("||ads.example^", RuleAction::Block);
    let allow = rule("x.js", RuleAction::Allow);
    let both = vec![block.clone(), allow.clone()];
    assert_eq!(decide(both, url, |_| {}), RequestAction::Allow);
    let stronger = vec![block.clone().priority(2_u32), allow];
    assert_eq!(decide(stronger, url, |_| {}), RequestAction::Block);
    let upgrade = vec![rule("", RuleAction::UpgradeScheme)];
    let secure = "https://ads.example/x.js";
    assert_eq!(
        decide(upgrade.clone(), url, |_| {}),
        RequestAction::Redirect(secure.to_owned())
    );
    assert_eq!(decide(upgrade, secure, |_| {}), RequestAction::Allow);
    let page = |request: &mut Request<'_>| request.kind = ResourceKind::Document;
    assert_eq!(decide(vec![block], url, page), RequestAction::Allow);
}

#[test]
fn conditions_look_at_the_requesting_page() {
    let url = "https://ads.example/x.js";
    let on = |domain: &str| vec![domain.to_owned()];
    let decide = |condition: RuleCondition| {
        decide(vec![Rule::new(condition, RuleAction::Block)], url, |_| {})
    };
    let block = RequestAction::Block;
    assert_eq!(
        decide(RuleCondition::new().initiators(on("news.example"))),
        block
    );
    let other = RuleCondition::new().initiators(on("ws.example"));
    assert_eq!(decide(other), RequestAction::Allow);
    let left_out = RuleCondition::new().excluded_initiators(on("news.example"));
    assert_eq!(decide(left_out), RequestAction::Allow);
}

#[test]
fn rules_without_effect_are_refused() {
    let change = HeaderChange::Remove {
        name: "Server".to_owned(),
    };
    let headers = rule("", RuleAction::ResponseHeaders(vec![change]));
    assert!(RuleSet::new(vec![headers], Kept::default()).is_err());
    let target = RuleAction::Redirect("javascript:1".to_owned());
    assert!(RuleSet::new(vec![rule("", target)], Kept::default()).is_err());
}
