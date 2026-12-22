//! Which addresses a pattern selects.
#![expect(clippy::unwrap_used, reason = "helpers of tests may fail like tests")]

use meow_module_api::UrlPattern;

fn matches(pattern: &str, url: &str) -> bool {
    pattern.parse::<UrlPattern>().unwrap().matches(url)
}

#[test]
fn a_domain_with_subdomains_does_not_match_lookalikes() {
    let pattern = "*://*.example.com/*";

    assert!(matches(pattern, "https://example.com/"));
    assert!(matches(pattern, "http://a.b.Example.com:8080/x?y=1#z"));
    assert!(matches(pattern, "https://example.com"));
    assert!(!matches(pattern, "https://badexample.com/"));
    assert!(!matches(pattern, "https://example.com.evil.net/"));
    assert!(!matches(pattern, "https://evil.net/?https://example.com/"));
    assert!(!matches(pattern, "https://example.com@evil.net/"));
    assert!(!matches(pattern, "file:///example.com/"));
}

#[test]
fn a_path_can_have_several_wildcards() {
    let pattern = "https://example.com/*/edit*";

    assert!(matches(pattern, "https://example.com/a/b/edit?draft"));
    assert!(!matches(pattern, "https://example.com/edit"));
    assert!(!matches("https://example.com/a*a", "https://example.com/a"));
    assert!(!matches("https://example.com/a", "https://example.com/ab"));
}

#[test]
fn all_addresses_means_web_and_file_addresses() {
    assert!(UrlPattern::all().matches("https://example.com/"));
    assert!(UrlPattern::all().matches("file:///home/note.txt"));
    assert!(!UrlPattern::all().matches("meow://settings/"));
    assert!(!UrlPattern::all().matches("about:blank"));
}

#[test]
fn malformed_patterns_are_rejected() {
    let missing_path = "*://example.com";
    for wrong in [
        "",
        "example.com",
        missing_path,
        "ftps://a/*",
        "*://*a.com/*",
        "https:///",
    ] {
        assert!(wrong.parse::<UrlPattern>().is_err(), "{wrong}");
    }
}
