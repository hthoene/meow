//! What an extension may access, summarized from its manifest.

use meow_ui_protocol::{ExtensionAccess, ExtensionPermission};
use serde::Deserialize;
use serde_json::Value;

/// Permissions that Chrome does not warn about either, because they concern only the extension
/// itself or need access to a website, which is listed on its own.
const HARMLESS: [&str; 29] = [
    "activeTab",
    "alarms",
    "background",
    "commands",
    "contextMenus",
    "cookies",
    "declarativeContent",
    "declarativeNetRequestFeedback",
    "declarativeNetRequestWithHostAccess",
    "dns",
    "fontSettings",
    "gcm",
    "identity",
    "idle",
    "offscreen",
    "power",
    "printerProvider",
    "scripting",
    "search",
    "sidePanel",
    "storage",
    "system.cpu",
    "system.display",
    "system.memory",
    "tts",
    "unlimitedStorage",
    "webRequest",
    "webRequestAuthProvider",
    "webRequestBlocking",
];

/// The parts of a manifest that ask for access.
#[derive(Deserialize)]
pub(super) struct Requests {
    /// Older extensions also name websites here, and a few permissions are objects.
    #[serde(default)]
    permissions: Vec<Value>,
    #[serde(default)]
    host_permissions: Vec<String>,
    #[serde(default)]
    content_scripts: Vec<ContentScript>,
}

#[derive(Deserialize)]
struct ContentScript {
    #[serde(default)]
    matches: Vec<String>,
}

impl Requests {
    pub(super) fn summarize(self) -> ExtensionAccess {
        let mut access = ExtensionAccess::default();
        for permission in &self.permissions {
            let name = match permission {
                Value::String(name) => name,
                Value::Object(details) => match details.keys().next() {
                    Some(name) => name,
                    None => continue,
                },
                _ => continue,
            };
            if is_site_pattern(name) {
                add_site(&mut access, name);
            } else if let Some(permission) = known(name) {
                access.permissions.push(permission);
            } else if !HARMLESS.contains(&name.as_str()) {
                access.other.push(name.clone());
            }
        }
        let scripts = self
            .content_scripts
            .iter()
            .flat_map(|script| &script.matches);
        for pattern in self.host_permissions.iter().chain(scripts) {
            add_site(&mut access, pattern);
        }
        if access.all_sites {
            access.sites.clear();
        }
        for list in [&mut access.sites, &mut access.other] {
            list.sort_unstable();
            list.dedup();
        }
        access.permissions.sort_unstable();
        access.permissions.dedup();
        access
    }
}

fn is_site_pattern(text: &str) -> bool {
    text == "<all_urls>" || text.contains("://")
}

/// Adds the host of a pattern such as `https://*.example.org/*`.
fn add_site(access: &mut ExtensionAccess, pattern: &str) {
    let host = pattern
        .split_once("://")
        .map(|(_, rest)| rest.split('/').next().unwrap_or(rest));
    match host {
        // A pattern for files has no host.
        None | Some("*" | "") => access.all_sites = true,
        // `*.com` covers so much that a list of sites would play it down.
        Some(host) if host.starts_with("*.") && host.matches('.').count() == 1 => {
            access.all_sites = true;
        }
        Some(host) => access.sites.push(host.to_owned()),
    }
}

fn known(name: &str) -> Option<ExtensionPermission> {
    Some(match name {
        "debugger" => ExtensionPermission::DebugPages,
        "proxy" | "vpnProvider" => ExtensionPermission::ControlNetwork,
        "management" => ExtensionPermission::ManageExtensions,
        "nativeMessaging" => ExtensionPermission::TalkToPrograms,
        "webAuthenticationProxy" => ExtensionPermission::AnswerPasskeys,
        "desktopCapture" | "tabCapture" | "pageCapture" => ExtensionPermission::CaptureScreen,
        "history" | "tabs" | "webNavigation" | "topSites" | "sessions" | "favicon"
        | "processes" => ExtensionPermission::ReadHistory,
        "clipboardRead" => ExtensionPermission::ReadClipboard,
        "clipboardWrite" => ExtensionPermission::WriteClipboard,
        "geolocation" => ExtensionPermission::ReadLocation,
        "privacy" | "contentSettings" | "browsingData" => ExtensionPermission::ChangePrivacy,
        "downloads" | "downloads.open" | "downloads.ui" => ExtensionPermission::ManageDownloads,
        "bookmarks" | "readingList" => ExtensionPermission::ManageBookmarks,
        "identity.email" => ExtensionPermission::ReadEmailAddress,
        "declarativeNetRequest" => ExtensionPermission::BlockContent,
        "notifications" => ExtensionPermission::ShowNotifications,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn access(manifest: &str) -> ExtensionAccess {
        serde_json::from_str::<Requests>(manifest)
            .unwrap()
            .summarize()
    }

    #[test]
    fn websites_come_from_every_place_in_the_manifest() {
        let access = access(
            r#"{
                "permissions": ["storage", "http://old.example/*"],
                "host_permissions": ["https://*.example.org/*", "https://old.example/a"],
                "content_scripts": [{"matches": ["*://example.com/*"]}]
            }"#,
        );
        assert!(!access.all_sites);
        assert_eq!(
            access.sites,
            ["*.example.org", "example.com", "old.example"]
        );
        assert!(access.permissions.is_empty() && access.other.is_empty());
    }

    #[test]
    fn a_pattern_for_every_website_replaces_the_list() {
        for pattern in [
            "<all_urls>",
            "*://*/*",
            "https://*/*",
            "file:///*",
            "*://*.com/*",
        ] {
            let manifest = serde_json::json!({
                "host_permissions": ["https://example.org/*", pattern],
            });
            let access = access(&manifest.to_string());
            assert!(access.all_sites && access.sites.is_empty(), "{pattern}");
        }
    }

    #[test]
    fn permissions_are_grouped_and_unknown_ones_stay_visible() {
        let access = access(
            r#"{"permissions": ["tabs", "alarms", "nativeMessaging", "history", "mindReading",
                {"usbDevices": []}]}"#,
        );
        let expected = [
            ExtensionPermission::TalkToPrograms,
            ExtensionPermission::ReadHistory,
        ];
        assert_eq!(access.permissions, expected);
        assert_eq!(access.other, ["mindReading", "usbDevices"]);
    }
}
