//! What Meow knows about an installed Chrome extension.

use std::fmt;

use meow_ui_protocol::{ExtensionAccess, ExtensionAction, ExtensionId};
use serde::Deserialize;
use serde_json::{Map, Value};
use thiserror::Error;

mod access;

/// Icons are drawn at up to twice this size in pixels.
const TOOLBAR_ICON_SIZE_PIXELS: u32 = 16;
/// The question about an extension from another program shows its icon larger.
const QUESTION_ICON_SIZE_PIXELS: u32 = 32;

/// An installed extension, whether it is switched on or not.
#[derive(Clone, PartialEq, Eq)]
pub struct Extension {
    pub id: ExtensionId,
    pub name: String,
    /// The text for its icon in the toolbar. None if it has no place there.
    pub title: Option<String>,
    /// The icon as a `data:` address.
    pub icon: Option<String>,
    pub access: ExtensionAccess,
    pub status: ExtensionStatus,
}

/// What the engine knows about an extension besides its files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionStatus {
    pub is_enabled: bool,
    pub source: ExtensionSource,
}

/// Who installed an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionSource {
    User,
    /// Another program on the computer, without asking.
    Program {
        /// The user already switched it on by means of the engine itself.
        is_confirmed: bool,
    },
}

/// Leaves out the icon, which is long and tells nothing.
impl fmt::Debug for Extension {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Extension")
            .field("id", &self.id)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Error)]
pub enum ManifestError {
    #[error("the manifest is no valid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    name: String,
    default_locale: Option<String>,
    action: Option<Action>,
    #[serde(default)]
    icons: Map<String, Value>,
    #[serde(flatten)]
    access: access::Requests,
}

#[derive(Deserialize)]
struct Action {
    default_title: Option<String>,
    default_icon: Option<Value>,
}

impl Extension {
    /// Reads the manifest of an extension. `read` loads a file of the extension, and `data_address`
    /// turns an icon with this path and content into a `data:` address.
    pub fn from_manifest(
        id: ExtensionId,
        status: ExtensionStatus,
        manifest: &[u8],
        read: impl Fn(&str) -> Option<Vec<u8>>,
        data_address: impl Fn(&str, &[u8]) -> String,
    ) -> Result<Self, ManifestError> {
        let manifest: Manifest = serde_json::from_slice(manifest)?;
        let locale = manifest.default_locale.as_deref();
        let name = translate(manifest.name, locale, &read);
        let size = match status.source {
            ExtensionSource::User => TOOLBAR_ICON_SIZE_PIXELS,
            ExtensionSource::Program { .. } => QUESTION_ICON_SIZE_PIXELS,
        };
        let action = manifest.action.as_ref();
        let own_icon = action.and_then(|action| match action.default_icon.as_ref()? {
            Value::String(path) => Some(path.as_str()),
            Value::Object(sizes) => best_icon(sizes, size),
            _ => None,
        });
        let icon = own_icon.or_else(|| best_icon(&manifest.icons, size));
        let icon = icon.and_then(|path| Some(data_address(path, &read(path)?)));
        let title = manifest.action.map(|action| {
            let title = action.default_title.filter(|title| !title.is_empty());
            title.map_or_else(|| name.clone(), |title| translate(title, locale, &read))
        });
        Ok(Self {
            id,
            name,
            title,
            icon,
            access: manifest.access.summarize(),
            status,
        })
    }

    /// The icon in the toolbar, for an extension with a place there.
    pub(crate) fn to_action(&self) -> Option<ExtensionAction> {
        Some(ExtensionAction {
            id: self.id.clone(),
            title: self.title.clone()?,
            icon: self.icon.clone(),
            badge: String::new(),
            enabled: true,
        })
    }
}

/// The smallest icon that is sharp on every screen, or the largest one there is.
fn best_icon(sizes: &Map<String, Value>, size_pixels: u32) -> Option<&str> {
    let mut icons: Vec<(u32, &str)> = sizes
        .iter()
        .filter_map(|(size, path)| Some((size.parse().ok()?, path.as_str()?)))
        .collect();
    icons.sort_unstable();
    let sharp = icons.iter().find(|(size, _)| *size >= 2 * size_pixels);
    sharp.or_else(|| icons.last()).map(|(_, path)| *path)
}

/// Replaces `__MSG_key__` with the text of the default language.
fn translate(text: String, locale: Option<&str>, read: impl Fn(&str) -> Option<Vec<u8>>) -> String {
    let translated = || {
        let key = text.strip_prefix("__MSG_")?.strip_suffix("__")?;
        let messages = read(&format!("_locales/{}/messages.json", locale?))?;
        let messages: Map<String, Value> = serde_json::from_slice(&messages).ok()?;
        let (_, message) = messages
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))?;
        Some(message.get("message")?.as_str()?.to_owned())
    };
    translated().unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(manifest: &str) -> Extension {
        parse_from(ExtensionSource::User, manifest)
    }

    fn parse_from(source: ExtensionSource, manifest: &str) -> Extension {
        let read = |path: &str| match path {
            "_locales/en/messages.json" => Some(br#"{"AppName":{"message":"Notes"}}"#.to_vec()),
            "missing.png" => None,
            _ => Some(vec![1]),
        };
        let address = |path: &str, _: &[u8]| format!("data:{path}");
        Extension::from_manifest(
            ExtensionId("id".to_owned()),
            ExtensionStatus {
                is_enabled: true,
                source,
            },
            manifest.as_bytes(),
            read,
            address,
        )
        .unwrap()
    }

    #[test]
    fn names_are_translated() {
        let extension = parse(r#"{"name":"__MSG_appName__","default_locale":"en","action":{}}"#);
        assert_eq!(extension.name, "Notes");
        let extension = parse(r#"{"name":"__MSG_other__","action":{}}"#);
        assert_eq!(extension.name, "__MSG_other__");
    }

    #[test]
    fn the_smallest_sharp_icon_is_used() {
        let icon =
            |icons: &str| parse(&format!(r#"{{"name":"a","action":{{}},"icons":{icons}}}"#)).icon;
        let sizes = r#"{"128":"128.png","16":"16.png","48":"48.png"}"#;
        assert_eq!(icon(sizes).as_deref(), Some("data:48.png"));
        assert_eq!(icon(r#"{"16":"16.png"}"#).as_deref(), Some("data:16.png"));
        assert_eq!(icon(r#"{"32":"missing.png"}"#), None);
        let source = ExtensionSource::Program {
            is_confirmed: false,
        };
        let manifest = format!(r#"{{"name":"a","icons":{sizes}}}"#);
        let icon = parse_from(source, &manifest).icon;
        assert_eq!(icon.as_deref(), Some("data:128.png"));
    }

    #[test]
    fn an_extension_without_action_has_no_place_in_the_toolbar() {
        assert!(parse(r#"{"name":"a"}"#).to_action().is_none());
        let extension = parse(r#"{"name":"a","action":{"default_title":"Open a"}}"#);
        assert_eq!(extension.to_action().unwrap().title, "Open a");
    }
}
