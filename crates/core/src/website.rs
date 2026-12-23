//! Which hosts belong to the same website.

use std::net::IpAddr;

use meow_ui_protocol::GroupName;
use url::Url;

/// The host in a web address, without user, password and port. Empty if there is none.
pub fn host_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or("", |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => name,
        _ => host,
    }
}

/// The website of a page, whose tabs form a group. It differs for each port of the same computer.
pub(crate) fn website(address: &str) -> Option<GroupName> {
    let url = Url::parse(address).ok()?;
    let host = url
        .host_str()
        .filter(|_| matches!(url.scheme(), "http" | "https"))?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    Some(GroupName(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }))
}

/// Whether two hosts belong to different websites, which are registrable domains.
pub fn is_third_party(host: &str, page_host: &str) -> bool {
    if host == page_host {
        return false;
    }
    let is_address = |host: &str| host.starts_with('[') || host.parse::<IpAddr>().is_ok();
    if is_address(host) || is_address(page_host) {
        return true;
    }
    match (psl::domain_str(host), psl::domain_str(page_host)) {
        (Some(domain), Some(page_domain)) => domain != page_domain,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_found_in_every_form_of_an_address() {
        assert_eq!(
            host_of("https://user:a@www.example.org:8080/a:1"),
            "www.example.org"
        );
        assert_eq!(host_of("http://[::1]:80/"), "[::1]");
        assert_eq!(host_of("http://[::1]/"), "[::1]");
        assert_eq!(host_of("https://example.org?a://b"), "example.org");
        assert_eq!(host_of("about:blank"), "");
    }

    #[test]
    fn each_port_of_a_computer_is_a_website() {
        let name = |address| website(address).map(|name| name.0);
        assert_eq!(
            name("http://localhost:3000/a").as_deref(),
            Some("localhost:3000")
        );
        assert_eq!(
            name("https://www.example.org/").as_deref(),
            Some("example.org")
        );
        for other in ["about:blank", "file:///home", "chrome://version", ""] {
            assert_eq!(name(other), None);
        }
    }

    #[test]
    fn websites_are_compared_by_their_registrable_domain() {
        assert!(!is_third_party("cdn.example.co.uk", "www.example.co.uk"));
        assert!(is_third_party("other.co.uk", "example.co.uk"));
        assert!(is_third_party("a.github.io", "b.github.io"));
        assert!(!is_third_party("localhost", "localhost"));
        assert!(is_third_party("10.0.0.1", "10.1.0.1"));
    }
}
