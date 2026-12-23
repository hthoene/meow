//! Applies the privacy settings and switches off connections to Google that Meow does not need.

use cef::{
    CefString, CommandLine, ImplCommandLine, ImplPreferenceManager, JsonParserOptions,
    JsonWriterOptions, parse_json, preference_manager_get_global, write_json,
};
use meow_core::{ConnectionPrivacy, HttpsMode, ProfileId, SecureDns, Site, WebsitePrivacy};
use serde_json::{Map, Value, json};
use tracing::error;

use crate::state::State;

/// Parts of Chromium that contact Google in the background for features that Meow does not have, or
/// that only work with a key for Google's services.
const UNUSED_FEATURES: [&str; 10] = [
    // Whether the AI mode of the search is available, asked at every start.
    "AimEnabled",
    // Describes the forms of every visited page to a server that rejects builds without a key.
    "AutofillServerCommunication",
    "NetworkTimeServiceQuerying",
    "OmniboxOnDeviceHeadProviderIncognito",
    "OmniboxOnDeviceHeadProviderNonIncognito",
    "OptimizationHints",
    "OptimizationTargetPrediction",
    // Sends part of a checksum for every page instead of only for suspicious ones.
    "SafeBrowsingHashPrefixRealTimeLookups",
    // Loads data for deciding when to offer a translation.
    "TranslateRankerEnforcement",
    "TranslateRankerQuery",
];
/// Safe Browsing reports downloads there, with their address and the pages that led to them. Without
/// an answer, Chromium goes on as if nothing was known. Behind a proxy this has no effect, because the
/// proxy looks up the server.
const NO_REPORTS: &str = "MAP sb-ssl.google.com ~NOTFOUND";
/// Collect the visited addresses of all profiles in one database outside of their folders, only to
/// decide which features to advertise. The second one crashes without the first.
const SHARED_RECORDS: [&str; 2] = [
    "SegmentationPlatformUkmEngine",
    "SegmentationPlatformUmaFromSqlDb",
];
/// Warns about websites without encryption in a dialog of Chrome instead of a page, which `error_page` could
/// not replace.
const DIALOG_FEATURE: &str = "HttpsFirstDialogUi";
/// Lets developers start Meow with an unpacked extension.
const RELEASE_ONLY_FEATURE: &str = "DisableLoadExtensionCommandLineSwitch";
/// The signal is sent with every request and visible to scripts.
const OPT_OUT_FEATURES: [&str; 2] = ["GlobalPrivacyControl", "GlobalPrivacyControlForce"];

const COOKIE_EXCEPTIONS: &str = "profile.content_settings.exceptions.cookies";
const ANY_SITE: &str = "*,";
const ALLOW: i32 = 1;

/// Preferences of Chromium with their value.
type Preferences = Vec<(&'static str, Value)>;

/// Chromium reads its features only once, while it starts.
pub(crate) fn configure(command_line: &CommandLine, send_opt_out: bool, google_key: Option<&str>) {
    let mut disabled = [&UNUSED_FEATURES[..], &SHARED_RECORDS].concat();
    disabled.push(DIALOG_FEATURE);
    if cfg!(debug_assertions) {
        disabled.push(RELEASE_ONLY_FEATURE);
    }
    extend(command_line, "disable-features", &disabled);
    if send_opt_out {
        extend(command_line, "enable-features", &OPT_OUT_FEATURES);
    }
    extend(command_line, "host-resolver-rules", &[NO_REPORTS]);
    if let Some(key) = google_key {
        let services = json!({ "api_keys": { "GOOGLE_API_KEY": key } }).to_string();
        command_line.append_switch_with_value(
            Some(&CefString::from("gaia-config-contents")),
            Some(&CefString::from(services.as_str())),
        );
    }
}

/// Adds to the list in a switch. CEF already disables features that crash without Chrome's own window.
pub(crate) fn extend(command_line: &CommandLine, switch: &str, more: &[&str]) {
    let switch = CefString::from(switch);
    let existing = CefString::from(&command_line.switch_value(Some(&switch))).to_string();
    let mut all: Vec<&str> = existing
        .split(',')
        .filter(|entry| !entry.is_empty())
        .collect();
    all.extend(more);
    command_line.remove_switch(Some(&switch));
    let all = CefString::from(all.join(",").as_str());
    command_line.append_switch_with_value(Some(&switch), Some(&all));
}

impl State {
    pub(crate) fn protect_profile(&self, profile: ProfileId, privacy: &WebsitePrivacy) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        let context = profile.context();
        let exceptions = read(&context, COOKIE_EXCEPTIONS);
        let mut preferences = profile_preferences(privacy, exceptions);
        // Without a key, Google would answer every question for its lists with an error.
        let uses_google = self.google_key.is_some() && privacy.safe_browsing;
        preferences.push(("safebrowsing.enabled", uses_google.into()));
        write(&context, preferences);
    }
}

pub(crate) fn protect_connections(privacy: &ConnectionPrivacy) {
    if let Some(browser) = preference_manager_get_global() {
        write(&browser, browser_preferences(privacy));
    }
}

/// `cookie_exceptions` are the ones Chromium has now.
fn profile_preferences(privacy: &WebsitePrivacy, cookie_exceptions: Value) -> Preferences {
    let blocks_cookies = privacy.block_third_party_cookies;
    let preload = if privacy.preload_pages { 1 } else { 2 };
    let local_addresses = if privacy.hide_local_addresses {
        "default_public_interface_only"
    } else {
        "default"
    };
    vec![
        (
            "profile.cookie_controls_mode",
            i32::from(blocks_cookies).into(),
        ),
        (
            COOKIE_EXCEPTIONS,
            with_exceptions(cookie_exceptions, &privacy.cookie_exceptions),
        ),
        // Related websites of one company would otherwise share cookies.
        (
            "privacy_sandbox.first_party_sets_enabled",
            (!blocks_cookies).into(),
        ),
        (
            "https_only_mode_enabled",
            (privacy.https == HttpsMode::Ask).into(),
        ),
        (
            "https_upgrades.policy.upgrades_enabled",
            (privacy.https != HttpsMode::Off).into(),
        ),
        (
            "https_upgrades.policy.http_allowlist",
            privacy.http_exceptions.iter().map(pattern).collect(),
        ),
        ("webrtc.ip_handling_policy", local_addresses.into()),
        ("net.network_prediction_options", preload.into()),
        (
            "browser.enable_spellchecking",
            privacy.check_spelling.into(),
        ),
        (
            "alternate_error_pages.enabled",
            privacy.detect_network_sign_in.into(),
        ),
        // Chromium has removed the advertising features behind these. They stay off if any returns.
        ("privacy_sandbox.m1.topics_enabled", false.into()),
        ("privacy_sandbox.m1.fledge_enabled", false.into()),
        ("privacy_sandbox.m1.ad_measurement_enabled", false.into()),
        // Meow has no place where these would appear.
        ("translate.enabled", false.into()),
        ("search.suggest_enabled", false.into()),
        // Needs a key for Google's services as well.
        ("profile.password_manager_leak_detection", false.into()),
    ]
}

/// Preferences that apply to all profiles.
fn browser_preferences(privacy: &ConnectionPrivacy) -> Preferences {
    let (mode, server) = match (privacy.secure_dns, &privacy.dns_server) {
        (SecureDns::Off, _) => ("off", ""),
        (SecureDns::Custom, Some(server)) => ("secure", server.as_str()),
        // Without a server, no website could be found.
        (SecureDns::Automatic | SecureDns::Custom, _) => ("automatic", ""),
    };
    vec![
        ("dns_over_https.templates", server.into()),
        ("dns_over_https.mode", mode.into()),
        ("user_experience_metrics.reporting_enabled", false.into()),
    ]
}

/// The site and its subdomains, the way Chromium writes it. Addresses in numbers have none.
fn pattern(site: &Site) -> String {
    let site = site.as_str();
    if site.parse::<std::net::Ipv4Addr>().is_ok() {
        site.to_owned()
    } else {
        format!("[*.]{site}")
    }
}

/// Replaces the exceptions for third-party cookies and keeps rules for single websites.
fn with_exceptions(current: Value, sites: &[Site]) -> Value {
    let mut rules = match current {
        Value::Object(rules) => rules,
        _ => Map::new(),
    };
    rules.retain(|pattern, _| !pattern.starts_with(ANY_SITE));
    for site in sites {
        let key = format!("{ANY_SITE}{}", pattern(site));
        rules.insert(key, json!({ "setting": ALLOW }));
    }
    Value::Object(rules)
}

pub(crate) fn read(manager: &impl ImplPreferenceManager, name: &str) -> Value {
    let mut value = manager.preference(Some(&CefString::from(name)));
    let text = write_json(value.as_mut(), JsonWriterOptions::default());
    serde_json::from_str(&CefString::from(&text).to_string()).unwrap_or_default()
}

/// Chromium saves its preferences. Values that are already there cost nothing. `Null` brings back the
/// value Chromium has on its own.
pub(crate) fn write(manager: &impl ImplPreferenceManager, preferences: Preferences) {
    for (name, value) in preferences {
        let is_default = value.is_null();
        let text = CefString::from(value.to_string().as_str());
        let mut value =
            parse_json(Some(&text), JsonParserOptions::default()).filter(|_| !is_default);
        // CEF insists on a place for the cause. A default string has none.
        let mut cause = CefString::from("");
        let key = CefString::from(name);
        if manager.set_preference(Some(&key), value.as_mut(), Some(&mut cause)) == 0 {
            // The cause may contain the value, which can be a website.
            error!(name, "cannot change a setting of Chromium");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(host: &str) -> Site {
        Site::try_from(host.to_owned()).unwrap()
    }

    fn value(preferences: &Preferences, name: &str) -> Value {
        let found = preferences.iter().find(|(known, _)| *known == name);
        found.unwrap().1.clone()
    }

    #[test]
    fn a_removed_exception_disappears_and_other_rules_stay() {
        let current = json!({
            "*,[*.]old.example": { "setting": 1 },
            "[*.]blocked.example,*": { "setting": 2 },
        });
        assert_eq!(
            with_exceptions(current, &[site("new.example"), site("10.0.0.1")]),
            json!({
                "[*.]blocked.example,*": { "setting": 2 },
                "*,[*.]new.example": { "setting": 1 },
                "*,10.0.0.1": { "setting": 1 },
            })
        );
    }

    #[test]
    fn https_can_be_preferred_required_and_ignored() {
        let modes = [HttpsMode::Automatic, HttpsMode::Ask, HttpsMode::Off].map(|https| {
            let privacy = WebsitePrivacy {
                https,
                ..WebsitePrivacy::default()
            };
            let preferences = profile_preferences(&privacy, Value::Null);
            (
                value(&preferences, "https_upgrades.policy.upgrades_enabled"),
                value(&preferences, "https_only_mode_enabled"),
            )
        });
        let expected = [(true, false), (true, true), (false, false)];
        assert_eq!(modes, expected.map(|(a, b)| (a.into(), b.into())));
    }

    #[test]
    fn a_custom_dns_server_that_is_missing_does_not_cut_the_connection() {
        let privacy = ConnectionPrivacy {
            secure_dns: SecureDns::Custom,
            ..ConnectionPrivacy::default()
        };
        let mode = value(&browser_preferences(&privacy), "dns_over_https.mode");
        assert_eq!(mode, "automatic");
    }
}
