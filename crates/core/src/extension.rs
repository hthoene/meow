//! What the interface shows of a Chrome extension.

use std::fmt;

use meow_ui_protocol::{ExtensionAction, ExtensionId};
use serde::Deserialize;
use serde_json::{Map, Value};
use thiserror::Error;

/// Icons are drawn at up to twice this size in pixels.
const ICON_SIZE_PIXELS: u32 = 16;

/// An installed and enabled extension with an icon in the toolbar.
#[derive(Clone, PartialEq, Eq)]
pub struct Extension {
    pub id: ExtensionId,
    pub name: String,
    /// The icon as a `data:` address.
    pub icon: Option<String>,
}

/// Leaves out the icon, which is long and tells nothing.
impl fmt::Debug for Extension {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Extension")
            .field("id", &self.id)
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
}

#[derive(Deserialize)]
struct Action {
    default_title: Option<String>,
    default_icon: Option<Value>,
}

impl Extension {
    /// Reads the manifest of an extension. `read` loads a file of the extension, and `data_address`
    /// turns an icon with this path and content into a `data:` address. Returns none for extensions
    /// without a place in the toolbar.
    pub fn from_manifest(
        id: ExtensionId,
        manifest: &[u8],
        read: impl Fn(&str) -> Option<Vec<u8>>,
        data_address: impl Fn(&str, &[u8]) -> String,
    ) -> Result<Option<Self>, ManifestError> {
        let manifest: Manifest = serde_json::from_slice(manifest)?;
        let Some(action) = manifest.action else {
            return Ok(None);
        };
        let title = action.default_title.filter(|title| !title.is_empty());
        let name = translate(
            title.unwrap_or(manifest.name),
            manifest.default_locale.as_deref(),
            &read,
        );
        let own_icon = action.default_icon.as_ref().and_then(|icon| match icon {
            Value::String(path) => Some(path.as_str()),
            Value::Object(sizes) => best_icon(sizes),
            _ => None,
        });
        let icon = own_icon.or_else(|| best_icon(&manifest.icons));
        let icon = icon.and_then(|path| Some(data_address(path, &read(path)?)));
        Ok(Some(Self { id, name, icon }))
    }

    pub(crate) fn to_action(&self) -> ExtensionAction {
        ExtensionAction {
            id: self.id.clone(),
            title: self.name.clone(),
            icon: self.icon.clone(),
            badge: String::new(),
            enabled: true,
        }
    }
}

/// The smallest icon that is sharp on every screen, or the largest one there is.
fn best_icon(sizes: &Map<String, Value>) -> Option<&str> {
    let mut icons: Vec<(u32, &str)> = sizes
        .iter()
        .filter_map(|(size, path)| Some((size.parse().ok()?, path.as_str()?)))
        .collect();
    icons.sort_unstable();
    let sharp = icons.iter().find(|(size, _)| *size >= 2 * ICON_SIZE_PIXELS);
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

    fn parse(manifest: &str) -> Option<Extension> {
        let read = |path: &str| match path {
            "_locales/en/messages.json" => Some(br#"{"AppName":{"message":"Notes"}}"#.to_vec()),
            "missing.png" => None,
            _ => Some(vec![1]),
        };
        let address = |path: &str, _: &[u8]| format!("data:{path}");
        Extension::from_manifest(
            ExtensionId("id".to_owned()),
            manifest.as_bytes(),
            read,
            address,
        )
        .unwrap()
    }

    #[test]
    fn names_are_translated() {
        let extension =
            parse(r#"{"name":"__MSG_appName__","default_locale":"en","action":{}}"#).unwrap();
        assert_eq!(extension.name, "Notes");
        let extension = parse(r#"{"name":"__MSG_other__","action":{}}"#).unwrap();
        assert_eq!(extension.name, "__MSG_other__");
    }

    #[test]
    fn the_smallest_sharp_icon_is_used() {
        let icon = |icons: &str| {
            parse(&format!(r#"{{"name":"a","action":{{}},"icons":{icons}}}"#))
                .unwrap()
                .icon
        };
        let sizes = r#"{"128":"128.png","16":"16.png","48":"48.png"}"#;
        assert_eq!(icon(sizes).as_deref(), Some("data:48.png"));
        assert_eq!(icon(r#"{"16":"16.png"}"#).as_deref(), Some("data:16.png"));
        assert_eq!(icon(r#"{"32":"missing.png"}"#), None);
    }

    #[test]
    fn an_extension_without_action_is_not_shown() {
        assert!(parse(r#"{"name":"a"}"#).is_none());
    }
}
