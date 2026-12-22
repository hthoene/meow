//! Patterns that select web addresses.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// Selects web addresses, in the match pattern syntax known from Chrome extensions.
///
/// - `<all_urls>` matches every `http`, `https`, `ws`, `wss`, `ftp` and `file` address.
/// - `*://*.example.com/*` matches `example.com` and all its subdomains over `http(s)` and `ws(s)`.
/// - `https://example.com/docs/*` matches one host and the paths below `/docs/`.
///
/// Ports are ignored. The host is compared without regard to case, the path is not.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UrlPattern {
    text: String,
    scheme: Scheme,
    host: HostRule,
    path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Scheme {
    All,
    Web,
    Exact(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum HostRule {
    Any,
    Exact(String),
    WithSubdomains(String),
}

impl UrlPattern {
    /// Matches every web address.
    pub fn all() -> Self {
        Self {
            text: "<all_urls>".to_owned(),
            scheme: Scheme::All,
            host: HostRule::Any,
            path: "*".to_owned(),
        }
    }

    /// The pattern as it was written.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether `url` is selected. Allocates nothing.
    pub fn matches(&self, url: &str) -> bool {
        let Some((scheme, rest)) = url.split_once("://") else {
            return false;
        };
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(authority_end);
        let path = path.split('#').next().unwrap_or_default();
        let path = if path.is_empty() { "/" } else { path };
        self.scheme.matches(scheme)
            && self.host.matches(host_of(authority))
            && glob(&self.path, path)
    }
}

impl Scheme {
    fn matches(&self, scheme: &str) -> bool {
        match self {
            Self::All => ["http", "https", "ws", "wss", "ftp", "file"].contains(&scheme),
            Self::Web => ["http", "https", "ws", "wss"].contains(&scheme),
            Self::Exact(own) => own == scheme,
        }
    }
}

impl HostRule {
    fn parse(host: &str) -> Option<Self> {
        let (rule, name): (fn(String) -> Self, _) = match host.strip_prefix("*.") {
            Some(domain) => (Self::WithSubdomains, domain),
            None if host == "*" => return Some(Self::Any),
            None => (Self::Exact, host),
        };
        let valid = !name.is_empty() && !name.contains(['*', '@']);
        valid.then(|| rule(name.to_ascii_lowercase()))
    }

    fn matches(&self, host: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Exact(own) => own.eq_ignore_ascii_case(host),
            Self::WithSubdomains(domain) => {
                let Some(start) = host.len().checked_sub(domain.len()) else {
                    return false;
                };
                let ends_with_domain = host
                    .get(start..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(domain));
                ends_with_domain && (start == 0 || host.as_bytes().get(start - 1) == Some(&b'.'))
            }
        }
    }
}

/// The host inside `user@host:port`, with the brackets of an IPv6 address.
fn host_of(authority: &str) -> &str {
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => name,
        _ => host,
    }
}

/// Matches `text` against `pattern`, where `*` stands for any number of characters.
fn glob(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let Some(last) = parts.next_back() else {
        return rest.is_empty();
    };
    for part in parts {
        let Some((_, after)) = rest.split_once(part) else {
            return false;
        };
        rest = after;
    }
    rest.ends_with(last)
}

impl FromStr for UrlPattern {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        if text == "<all_urls>" {
            return Ok(Self::all());
        }
        parse(text).ok_or_else(|| Error::invalid("a pattern looks like `*://*.example.com/*`"))
    }
}

fn parse(text: &str) -> Option<UrlPattern> {
    let (scheme, rest) = text.split_once("://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let scheme = match scheme {
        "*" => Scheme::Web,
        "http" | "https" | "ws" | "wss" | "ftp" | "file" => Scheme::Exact(scheme.to_owned()),
        _ => return None,
    };
    let host = match (&scheme, host) {
        (Scheme::Exact(name), "") if name == "file" => HostRule::Any,
        _ => HostRule::parse(host)?,
    };
    Some(UrlPattern {
        text: text.to_owned(),
        scheme,
        host,
        path: path.to_owned(),
    })
}

impl TryFrom<String> for UrlPattern {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        text.parse()
    }
}

impl From<UrlPattern> for String {
    fn from(pattern: UrlPattern) -> Self {
        pattern.text
    }
}

impl fmt::Display for UrlPattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}
