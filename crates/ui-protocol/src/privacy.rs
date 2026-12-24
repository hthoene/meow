use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The host of a website in lower case, such as `example.org`. It stands for its subdomains too.
/// `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(try_from = "String")]
#[cfg_attr(test, ts(as = "String"))]
pub struct Site(String);

impl Site {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Site {
    type Error = InvalidSite;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let is_known = |byte: u8| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        };
        let is_label = |label: &str| !label.is_empty() && label.bytes().all(is_known);
        if value.split('.').all(is_label) {
            Ok(Self(value))
        } else {
            Err(InvalidSite)
        }
    }
}

impl fmt::Debug for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Site(..)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a website must be written as its host in lower case")]
pub struct InvalidSite;

/// The address of a DNS server that is asked over HTTPS. It can identify the user, so `Debug` hides
/// it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(try_from = "String")]
#[cfg_attr(test, ts(as = "String"))]
pub struct DnsServer(String);

impl DnsServer {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DnsServer {
    type Error = InvalidDnsServer;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let has_host = value
            .strip_prefix("https://")
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with(['/', '?', '#']));
        // Chromium separates several servers with spaces.
        if has_host && !value.contains(char::is_whitespace) {
            Ok(Self(value))
        } else {
            Err(InvalidDnsServer)
        }
    }
}

impl fmt::Debug for DnsServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DnsServer(..)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a DNS server must be an address that starts with https://")]
pub struct InvalidDnsServer;

/// What happens with websites that are reached without encryption.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum HttpsMode {
    /// Tries HTTPS first and falls back without asking.
    #[default]
    Automatic,
    /// Asks before a website opens without HTTPS.
    Ask,
    Off,
}

/// Whether the names of websites are looked up over an encrypted connection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum SecureDns {
    /// Uses the DNS server of the system, encrypted if it supports that.
    #[default]
    Automatic,
    /// Uses only [`ConnectionPrivacy::dns_server`].
    Custom,
    Off,
}

/// The privacy settings as the interface shows them. They are stored in two places, because Chromium
/// has some of them only once for all profiles.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Privacy {
    #[serde(flatten)]
    pub websites: WebsitePrivacy,
    #[serde(flatten)]
    pub connections: ConnectionPrivacy,
}

/// Protection against tracking and connections to Google, for each profile. This is also the stored
/// form, so new fields need a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a setting of its own"
)]
pub struct WebsitePrivacy {
    pub block_third_party_cookies: bool,
    /// Websites that may use third-party cookies anyway.
    pub cookie_exceptions: Vec<Site>,
    pub https: HttpsMode,
    /// Websites that open without HTTPS.
    pub http_exceptions: Vec<Site>,
    /// Keeps websites from learning the addresses in the local network through WebRTC.
    pub hide_local_addresses: bool,
    /// Loads pages in advance if the current one suggests it.
    pub preload_pages: bool,
    /// Loads a dictionary from Google once for each language.
    pub check_spelling: bool,
    /// Asks Google whether a network wants a sign-in when secure pages fail to load.
    pub detect_network_sign_in: bool,
    /// Otherwise Chromium leaves this to the password manager of the user.
    pub offer_to_save_passwords: bool,
}

/// How all profiles connect to websites. This is also the stored form, so new fields need a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct ConnectionPrivacy {
    /// Global Privacy Control. Changes need a restart.
    pub send_opt_out: bool,
    pub secure_dns: SecureDns,
    pub dns_server: Option<DnsServer>,
}

impl Default for WebsitePrivacy {
    fn default() -> Self {
        Self {
            block_third_party_cookies: true,
            cookie_exceptions: Vec::new(),
            https: HttpsMode::default(),
            http_exceptions: Vec::new(),
            hide_local_addresses: true,
            preload_pages: true,
            check_spelling: true,
            detect_network_sign_in: false,
            offer_to_save_passwords: true,
        }
    }
}

impl Default for ConnectionPrivacy {
    fn default() -> Self {
        Self {
            send_opt_out: true,
            secure_dns: SecureDns::default(),
            dns_server: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exceptions_are_hosts_only() {
        let parse = |site: &str| Site::try_from(site.to_owned());
        assert!(parse("shop.example.org").is_ok());
        assert!(parse("192.168.0.1").is_ok());
        for invalid in [
            "",
            "*",
            "example..org",
            "Example.org",
            "example.org/",
            "a.b,*",
        ] {
            assert!(parse(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn dns_servers_are_asked_over_https() {
        let parse = |server: &str| DnsServer::try_from(server.to_owned());
        assert!(parse("https://dns.example/dns-query{?dns}").is_ok());
        for invalid in [
            "",
            "https://",
            "https:///x",
            "http://dns.example",
            "https://a b",
        ] {
            assert!(parse(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn settings_from_before_privacy_existed_get_the_protection() {
        let privacy = serde_json::from_str::<Privacy>("{}").unwrap();
        assert_eq!(privacy, Privacy::default());
        assert!(privacy.websites.block_third_party_cookies);
    }
}
