use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ColorMode {
    #[default]
    Dark,
    PitchBlack,
    Light,
}

/// A colour written as `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(try_from = "String")]
#[cfg_attr(test, ts(as = "String"))]
pub struct HexColor(String);

impl HexColor {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for HexColor {
    type Error = InvalidColor;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.strip_prefix('#') {
            Some(digits) if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) => {
                Ok(Self(value))
            }
            _ => Err(InvalidColor),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a colour must be written as #rrggbb")]
pub struct InvalidColor;

/// Colours the user chose. `None` keeps the colour of the theme.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct Colors {
    pub accent: Option<HexColor>,
    /// Has no effect in pitch black, which is always `#000000`.
    pub background: Option<HexColor>,
    pub text: Option<HexColor>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TabPlacement {
    #[default]
    Top,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum AddressBarWidth {
    #[default]
    Full,
    /// Shorter and in the middle of the window.
    Centered,
}

/// Where the parts of the interface are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct Layout {
    pub tabs: TabPlacement,
    pub address_bar: AddressBarWidth,
}

/// How Meow looks. Each mode keeps its own colours. This is also the stored form, so new fields
/// need a default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub mode: ColorMode,
    pub dark: Colors,
    pub pitch_black: Colors,
    pub light: Colors,
    pub layout: Layout,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_appearance_rejects_values_that_are_no_colour() {
        let parse = |accent: &str| {
            serde_json::from_str::<Appearance>(&format!(r#"{{"dark":{{"accent":"{accent}"}}}}"#))
        };
        assert!(parse("#12abEF").is_ok());
        assert!(parse("red;}").is_err());
        assert!(parse("#12abé").is_err());
    }

    #[test]
    fn appearance_stored_before_layouts_existed_keeps_tabs_on_top() {
        let stored = r#"{"mode":"pitchBlack"}"#;
        let appearance = serde_json::from_str::<Appearance>(stored).unwrap();
        assert_eq!(appearance.mode, ColorMode::PitchBlack);
        assert_eq!(appearance.layout.tabs, TabPlacement::Top);
        assert_eq!(appearance.layout.address_bar, AddressBarWidth::Full);
    }
}
