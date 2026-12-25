//! Cookies the way the developer tools describe them.

use meow_core::Domain;
use serde_json::{Map, Value, json};

/// What belongs to a cookie besides its place and its end.
const FIELDS: [&str; 9] = [
    "name",
    "value",
    "path",
    "httpOnly",
    "secure",
    "sameSite",
    "partitionKey",
    "priority",
    "sourceScheme",
];

fn text<'a>(cookie: &'a Value, name: &str) -> &'a str {
    cookie.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// All cookies in the answer to [`LIST`].
pub(super) fn list(answer: &Value) -> &[Value] {
    let cookies = answer.get("cookies").and_then(Value::as_array);
    cookies.map_or(&[], Vec::as_slice)
}

pub(super) const LIST: &str = "Network.getAllCookies";

/// The website that a cookie belongs to. That is the page if a website stored it while it was embedded there.
pub(super) fn domain(cookie: &Value) -> Domain {
    let page = cookie.pointer("/partitionKey/topLevelSite");
    page.and_then(Value::as_str)
        .and_then(Domain::of)
        .unwrap_or_else(|| Domain::of_host(text(cookie, "domain")))
}

/// The parameters of `Network.deleteCookies`.
pub(super) fn removal(cookie: &Value) -> Value {
    pick(cookie, &["name", "domain", "path", "partitionKey"]).into()
}

/// The parameters of `Network.setCookie`.
pub(super) fn addition(cookie: &Value) -> Value {
    let mut parameters = pick(cookie, &FIELDS);
    let domain = text(cookie, "domain");
    // One without a dot belongs to this host alone, which only an address can say.
    if domain.starts_with('.') {
        parameters.insert("domain".to_owned(), domain.into());
    } else {
        let scheme = match cookie.get("secure") {
            Some(Value::Bool(true)) => "https",
            _ => "http",
        };
        let address = format!("{scheme}://{domain}{}", text(cookie, "path"));
        parameters.insert("url".to_owned(), address.into());
    }
    // The others end with the session, and Chromium says so with a negative number.
    let end = cookie.get("expires").and_then(Value::as_f64);
    if let Some(end) = end.filter(|end| *end > 0.0) {
        parameters.insert("expires".to_owned(), json!(end));
    }
    parameters.into()
}

fn pick(cookie: &Value, fields: &[&str]) -> Map<String, Value> {
    let known = fields
        .iter()
        .filter_map(|field| Some(((*field).to_owned(), cookie.get(field)?.clone())));
    known.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cookie_returns_to_where_it_was() {
        let cookie = json!({
            "name": "a", "value": "1", "domain": "app.site.example", "path": "/x", "expires": -1,
            "size": 2, "httpOnly": true, "secure": true, "session": true,
        });
        assert_eq!(
            addition(&cookie),
            json!({
                "name": "a", "value": "1", "path": "/x", "httpOnly": true, "secure": true,
                "url": "https://app.site.example/x",
            })
        );
        let cookie = json!({
            "name": "a", "value": "", "domain": ".site.example", "path": "/", "expires": 5.5,
        });
        let addition = addition(&cookie);
        assert_eq!(addition["domain"], ".site.example");
        assert_eq!(addition["expires"], 5.5);
        assert_eq!(addition.get("url"), None);
    }

    #[test]
    fn embedded_cookies_belong_to_the_page() {
        let embedded = json!({
            "domain": "chat.example",
            "partitionKey": { "topLevelSite": "https://site.example", "hasCrossSiteAncestor": true },
        });
        assert_eq!(domain(&embedded).as_str(), "site.example");
        let own = json!({ "domain": ".www.site.example" });
        assert_eq!(domain(&own).as_str(), "site.example");
    }
}
