//! What a website says about itself in its web app manifest.

use meow_ui_protocol::WebsiteName;
use serde_json::Value;
use url::{Host, Url};

use super::name;
use crate::website::website_name;

/// Longer names have a shorter form for places like these.
const LONG_NAME: usize = 30;
const MAX_ADDRESS_BYTES: usize = 2048;
/// The largest size that systems show.
const WANTED_ICON_PIXELS: u32 = 256;

/// A website that the user can install.
#[derive(PartialEq, Eq)]
pub(crate) struct Offer {
    /// Tells the apps of a website apart. It stays the same when the website changes everything else.
    pub(crate) identity: String,
    pub(crate) name: String,
    /// Where the app starts.
    pub(crate) address: String,
    pub(crate) website: WebsiteName,
    pub(crate) icon: Option<String>,
}

/// Whether nobody else can change what a page of this website contains.
fn is_trustworthy(address: &Url) -> bool {
    match address.scheme() {
        "https" => true,
        "http" => match address.host() {
            Some(Host::Domain(name)) => name == "localhost" || name.ends_with(".localhost"),
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            None => false,
        },
        _ => false,
    }
}

/// The address of a manifest that is worth loading.
pub(crate) fn manifest_address(page: &str, manifest: &str) -> Option<String> {
    let (page, manifest) = (Url::parse(page).ok()?, Url::parse(manifest).ok()?);
    let is_usable = is_trustworthy(&page) && is_trustworthy(&manifest);
    (is_usable && manifest.as_str().len() <= MAX_ADDRESS_BYTES).then(|| manifest.into())
}

/// Returns none if the website does not want to be a program, or anything in there leads to another website.
pub(crate) fn read(content: &[u8], address: &str, page: &str) -> Option<Offer> {
    let content = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(content);
    let manifest: Value = serde_json::from_slice(content).ok()?;
    let (address, page) = (Url::parse(address).ok()?, Url::parse(page).ok()?);
    let text = |key: &str| manifest.get(key).and_then(Value::as_str);
    let own = |url: Url| {
        let is_own = url.origin() == page.origin() && url.as_str().len() <= MAX_ADDRESS_BYTES;
        is_own.then_some(url)
    };
    if !is_trustworthy(&page) || !has_own_window(&manifest) {
        return None;
    }
    let start = match text("start_url") {
        Some(start) => own(address.join(start).ok()?)?,
        None => own(page.clone())?,
    };
    let identity = text("id").filter(|id| !id.is_empty());
    let identity = identity.and_then(|id| own(start.join(id).ok()?));
    let mut identity = identity.unwrap_or_else(|| start.clone());
    identity.set_fragment(None);
    let website = website_name(start.as_str())?;
    let short = text("short_name").filter(|name| !name.trim().is_empty());
    let name = text("name").filter(|name| !name.trim().is_empty());
    let name = match (name, short) {
        (Some(name), Some(short)) if name.chars().count() > LONG_NAME => short,
        (Some(name), _) | (None, Some(name)) => name,
        (None, None) => return None,
    };
    Some(Offer {
        identity: identity.into(),
        name: name::clean(name, &website),
        address: start.into(),
        website,
        icon: best_icon(&manifest, &address),
    })
}

fn has_own_window(manifest: &Value) -> bool {
    const KNOWN: [&str; 6] = [
        "fullscreen",
        "standalone",
        "minimal-ui",
        "window-controls-overlay",
        "tabbed",
        "browser",
    ];
    let wanted = manifest.get("display_override").and_then(Value::as_array);
    let mut wanted = wanted.into_iter().flatten().chain(manifest.get("display"));
    let first = wanted.find_map(|mode| mode.as_str().filter(|mode| KNOWN.contains(mode)));
    first.is_some_and(|mode| mode != "browser")
}

/// The smallest one that is large enough, or else the largest.
fn best_icon(manifest: &Value, address: &Url) -> Option<String> {
    let icons = manifest.get("icons").and_then(Value::as_array)?;
    let rated = icons.iter().filter_map(|icon| {
        let text = |key: &str| icon.get(key).and_then(Value::as_str).unwrap_or_default();
        let source = address.join(Some(text("src")).filter(|source| !source.is_empty())?);
        let source = source.ok().filter(is_trustworthy)?;
        // Icons for a certain shape have wide margins, and single-coloured ones are meant for other places.
        let purpose = text("purpose");
        let is_usual = purpose.is_empty() || purpose.split(' ').any(|purpose| purpose == "any");
        let sizes = text("sizes").split_whitespace().filter_map(|size| {
            let (width, _) = size.split_once(['x', 'X'])?;
            width.parse::<u32>().ok()
        });
        let size = sizes.max().unwrap_or_default();
        let excess = size.saturating_sub(WANTED_ICON_PIXELS);
        let is_drawing = text("type") == "image/svg+xml" || source.path().contains(".svg");
        let rating = (
            is_usual,
            !is_drawing,
            size.min(WANTED_ICON_PIXELS),
            u32::MAX - excess,
        );
        Some((rating, source))
    });
    let (_, source) = rated.max_by_key(|(rating, _)| *rating)?;
    (source.as_str().len() <= MAX_ADDRESS_BYTES).then(|| source.into())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PAGE: &str = "https://www.railguide.example/trips?from=1";
    const MANIFEST: &str = "https://www.railguide.example/files/app.json";

    fn read_json(manifest: &Value) -> Option<Offer> {
        read(manifest.to_string().as_bytes(), MANIFEST, PAGE)
    }

    #[test]
    fn a_complete_manifest_becomes_an_offer() {
        let offer = read_json(&json!({
            "name": "Railguide",
            "short_name": "Rail",
            "start_url": "../?source=app",
            "id": "/#a",
            "display": "standalone",
            "icons": [
                {"src": "a.svg", "sizes": "any", "type": "image/svg+xml"},
                {"src": "s.png", "sizes": "48x48"},
                {"src": "m.png", "sizes": "512x512", "purpose": "maskable"},
                {"src": "xl.png", "sizes": "1024x1024"},
                {"src": "l.png", "sizes": "512x512", "purpose": "any maskable"},
            ],
        }));
        let offer = offer.unwrap();
        assert_eq!(offer.address, "https://www.railguide.example/?source=app");
        assert_eq!(offer.identity, "https://www.railguide.example/");
        assert_eq!(offer.name, "Railguide");
        let icon = "https://www.railguide.example/files/l.png";
        assert_eq!(offer.icon.as_deref(), Some(icon));
    }

    #[test]
    fn only_websites_with_a_window_and_start_of_their_own_are_offered() {
        let with = |key: &str, value: Value| {
            let mut manifest = json!({"name": "a", "start_url": "/", "display": "minimal-ui"});
            manifest[key] = value;
            read_json(&manifest)
        };
        assert!(with("theme_color", json!("red")).is_some());
        for (key, value) in [
            ("display", json!("browser")),
            ("display", json!(1)),
            ("display_override", json!(["new", "browser"])),
            ("start_url", json!("https://other.example/")),
            ("start_url", json!("javascript:alert(1)")),
            ("name", json!(" ")),
        ] {
            assert!(with(key, value.clone()).is_none(), "{key} {value}");
        }
        // An app cannot take the identity of another website.
        let other = with("id", json!("https://other.example/")).unwrap();
        assert_eq!(other.identity, "https://www.railguide.example/");
        assert!(read(b"[]", MANIFEST, PAGE).is_none());
        assert!(read(b"{", MANIFEST, PAGE).is_none());
    }

    #[test]
    fn only_pages_that_nobody_can_change_on_the_way_are_offered() {
        let is_usable = |page: &str| manifest_address(page, "https://a.example/m").is_some();
        for page in [
            "https://a.example/",
            "http://localhost:3000/",
            "http://127.0.0.1/",
        ] {
            assert!(is_usable(page), "{page}");
        }
        for page in [
            "http://a.example/",
            "file:///a",
            "meow://settings/",
            "http://10.0.0.1/",
            "",
        ] {
            assert!(!is_usable(page), "{page}");
        }
        assert!(manifest_address("https://a.example/", "data:application/json,{}").is_none());
    }
}
