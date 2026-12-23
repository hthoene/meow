//! What is visible where no page has drawn anything yet.

use meow_ui_protocol::{Appearance, ColorMode};

/// The colour behind all pages, which has to be the one that the pages of the interface have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backdrop {
    /// Also decides which colours websites and the engine itself prefer.
    pub is_dark: bool,
    /// Written as `0xrrggbb`.
    pub color: u32,
}

/// The value of `--s2g-page` in the theme.
const DARK: u32 = 0x000e_0e0e;
const LIGHT: u32 = 0x00fa_f8f3;

impl Backdrop {
    pub(crate) fn of(appearance: &Appearance) -> Self {
        let chosen = || Some(appearance.colors().background.as_ref()?.value());
        Self {
            is_dark: appearance.mode != ColorMode::Light,
            color: match appearance.mode {
                ColorMode::Dark => chosen().unwrap_or(DARK),
                ColorMode::PitchBlack => 0,
                ColorMode::Light => chosen().unwrap_or(LIGHT),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_are_those_of_the_theme() {
        let modes = [
            (
                DARK,
                include_str!("../../../ui/vendor/slop2gether-theme/modes/keynote.css"),
            ),
            (
                LIGHT,
                include_str!("../../../ui/vendor/slop2gether-theme/modes/daylight.css"),
            ),
        ];
        for (color, style) in modes {
            assert!(style.contains(&format!("--s2g-page: #{color:06x};")));
        }
    }

    #[test]
    fn the_background_of_the_user_counts_except_in_pitch_black() {
        let color = |mode: &str| {
            let colors = r##"{ "background": "#1B2a41" }"##;
            let appearance = format!(
                r#"{{ "mode": "{mode}", "dark": {colors}, "pitchBlack": {colors}, "light": {{}} }}"#
            );
            Backdrop::of(&serde_json::from_str(&appearance).unwrap()).color
        };
        assert_eq!(color("dark"), 0x001b_2a41);
        assert_eq!(color("pitchBlack"), 0);
        assert_eq!(color("light"), LIGHT);
    }
}
