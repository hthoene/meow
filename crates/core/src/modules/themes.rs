//! The look of the browser in the form modules know.

use std::sync::{PoisonError, RwLock};

use meow_module_api::{
    Error, Result,
    theme::{Theme, ThemeMode, Themes},
};
use meow_ui_protocol::{Appearance, ColorMode, Colors, HexColor};
use serde_json::json;

use super::{host::ModuleHost, mailbox::Task};

/// The modes with the name that modules use for them.
const MODES: [(ColorMode, &str); 3] = [
    (ColorMode::Dark, "meow:dark"),
    (ColorMode::PitchBlack, "meow:pitch-black"),
    (ColorMode::Light, "meow:light"),
];

/// What the user chose, readable on the threads of the modules.
#[derive(Default)]
pub(crate) struct ActiveTheme(RwLock<Look>);

#[derive(Clone, Default)]
struct Look {
    appearance: Appearance,
    language: String,
}

impl ActiveTheme {
    /// Returns the theme if it is another one now.
    pub(super) fn replace(&self, appearance: &Appearance, language: &str) -> Option<Theme> {
        let look = Look {
            appearance: appearance.clone(),
            language: language.to_owned(),
        };
        let theme = look.theme(look.appearance.mode);
        let mut current = self.0.write().unwrap_or_else(PoisonError::into_inner);
        let is_other = current.theme(current.appearance.mode) != theme;
        *current = look;
        is_other.then_some(theme)
    }

    pub(super) fn appearance(&self) -> Appearance {
        self.get().appearance
    }

    /// The colours and the language for a page that a module shows, as JSON.
    pub(crate) fn look(&self) -> String {
        let Look {
            appearance,
            language,
        } = self.get();
        json!({ "appearance": appearance, "language": language }).to_string()
    }

    pub(super) fn attributes(&self) -> String {
        attributes(&self.appearance())
    }

    pub(super) fn language(&self) -> String {
        self.get().language
    }

    fn get(&self) -> Look {
        let look = self.0.read().unwrap_or_else(PoisonError::into_inner);
        look.clone()
    }
}

impl Look {
    fn theme(&self, mode: ColorMode) -> Theme {
        let is_german = self.language.split('-').next() == Some("de");
        let id = MODES.iter().find(|(known, _)| *known == mode);
        let id = id.map_or_default(|(_, id)| *id);
        let (title, german, brightness, colors) = match mode {
            ColorMode::Dark => ("Dark", "Dunkel", ThemeMode::Dark, &self.appearance.dark),
            ColorMode::PitchBlack => {
                let colors = &self.appearance.pitch_black;
                ("Pitch black", "Tiefschwarz", ThemeMode::Black, colors)
            }
            ColorMode::Light => ("Light", "Hell", ThemeMode::Light, &self.appearance.light),
        };
        let title = if is_german { german } else { title };
        Theme::new(id, title)
            .mode(brightness)
            .tokens(tokens(mode, colors))
    }
}

/// The colours that the user changed with their name. All others are those of the built-in theme.
fn changed(mode: ColorMode, colors: &Colors) -> impl Iterator<Item = (&'static str, &HexColor)> {
    // Pitch black is always real black.
    let background = colors
        .background
        .as_ref()
        .filter(|_| mode != ColorMode::PitchBlack);
    let colors = [
        ("accent", colors.accent.as_ref()),
        ("background", background),
        ("text", colors.text.as_ref()),
    ];
    let colors = colors.into_iter();
    colors.filter_map(|(name, color)| Some((name, color?)))
}

fn tokens(mode: ColorMode, colors: &Colors) -> Vec<(String, String)> {
    let tokens = changed(mode, colors).map(|(name, color)| {
        let name = if name == "background" { "page" } else { name };
        (format!("s2g-{name}"), color.as_str().to_owned())
    });
    tokens.collect()
}

/// The attributes of the root element that choose these colours, which `ui/src/appearance.ts` sets as well.
fn attributes(appearance: &Appearance) -> String {
    let (theme, mode) = match appearance.mode {
        ColorMode::Dark => ("keynote", "dark"),
        ColorMode::PitchBlack => ("keynote", "pitchBlack"),
        ColorMode::Light => ("daylight", "light"),
    };
    let colors = changed(appearance.mode, appearance.colors());
    let colors = colors.map(|(name, color)| format!(" data-custom-{name}=\"{}\"", color.as_str()));
    let colors: String = colors.collect();
    format!("data-s2g-theme=\"{theme}\" data-mode=\"{mode}\"{colors}")
}

impl Themes for ModuleHost {
    fn current(&self) -> Result<Theme> {
        let look = self.shared.theme.get();
        Ok(look.theme(look.appearance.mode))
    }

    fn list(&self) -> Result<Vec<Theme>> {
        let look = self.shared.theme.get();
        Ok(MODES.iter().map(|(mode, _)| look.theme(*mode)).collect())
    }

    fn activate(&self, id: &str) -> Result<()> {
        let known = MODES.iter().find(|(_, known)| *known == id);
        let (mode, _) = known.ok_or_else(|| Error::not_found("the theme"))?;
        self.post(0, Task::SetColorMode(*mode))
    }

    fn save(&self, _theme: Theme) -> Result<()> {
        Err(Error::unsupported("own themes"))
    }

    fn remove(&self, _id: &str) -> Result<()> {
        Err(Error::unsupported("own themes"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_visible_change_is_another_theme() {
        let active = ActiveTheme::default();
        let mut appearance = Appearance::default();
        active.replace(&appearance, "en-US");
        appearance.light.accent = "#112233".to_owned().try_into().ok();
        assert!(active.replace(&appearance, "en-US").is_none());

        appearance.mode = ColorMode::Light;
        let theme = active.replace(&appearance, "de").unwrap();
        assert_eq!((&*theme.id, &*theme.title), ("meow:light", "Hell"));
        let accent = ("s2g-accent".to_owned(), "#112233".to_owned());
        assert_eq!(theme.tokens, [accent]);
    }
}
