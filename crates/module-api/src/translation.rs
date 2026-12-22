//! Texts of a manifest in further languages.

use std::{collections::BTreeMap, mem};

use crate::{contribute::Contributions, manifest::Manifest, settings::SettingKind};

manifest_record! {
    /// The texts of a [`Manifest`] in one language.
    ///
    /// ```
    /// use meow_module_api::{ApiVersion, Manifest, Translation};
    ///
    /// let german = Translation::new("de").texts([("Notes".to_owned(), "Notizen".to_owned())]);
    /// let manifest = Manifest::new("notes", "Notes", "1.0.0", ApiVersion::CURRENT).translations([german]);
    ///
    /// assert_eq!(manifest.localized("de-AT").name, "Notizen");
    /// assert_eq!(manifest.localized("fr").name, "Notes");
    /// ```
    pub struct Translation {
        /// Language as a BCP 47 tag, such as `de` or `pt-BR`.
        language: String,
        ;
        /// From each English text of the manifest to its translation. A missing text stays English. Labels
        /// that the module sets while it runs can be here too.
        texts: BTreeMap<String, String>,
    }
}

impl Manifest {
    /// The manifest with its texts in the language `locale`, a BCP 47 tag such as `de-AT`.
    ///
    /// Without a translation for `de-AT` the one for `de` is used. Whatever has none stays English.
    #[must_use]
    pub fn localized(&self, locale: &str) -> Self {
        let mut localized = self.clone();
        if let Some(translation) = self.translation(locale) {
            localized.visit_texts(|text| {
                if let Some(translated) = translation.texts.get(text) {
                    translated.clone_into(text);
                }
            });
        }
        localized
    }

    /// A label that the module set while it runs, in the language `locale` if the manifest translates it.
    pub fn translate(&self, locale: &str, text: &str) -> String {
        let translated = self
            .translation(locale)
            .and_then(|translation| translation.texts.get(text));
        translated.map_or(text, String::as_str).to_owned()
    }

    /// Texts of the manifest without a translation into the language `locale`, for tests of modules.
    pub fn untranslated(&self, locale: &str) -> Vec<String> {
        let translation = self.translation(locale);
        let mut missing = Vec::new();
        self.clone().visit_texts(|text| {
            let known = translation.is_some_and(|known| known.texts.contains_key(text));
            if !known && !text.is_empty() {
                missing.push(mem::take(text));
            }
        });
        missing
    }

    /// The translation that fits `locale` best, first with its region and then without.
    fn translation(&self, locale: &str) -> Option<&Translation> {
        let find = |tag: &str| {
            self.translations
                .iter()
                .find(|translation| translation.language.eq_ignore_ascii_case(tag))
        };
        let mut tag = locale;
        loop {
            if let Some(translation) = find(tag) {
                return Some(translation);
            }
            tag = tag.rsplit_once('-')?.0;
        }
    }

    /// Passes every text that users see.
    fn visit_texts(&mut self, mut visit: impl FnMut(&mut String)) {
        visit(&mut self.name);
        visit(&mut self.description);
        let Contributions {
            commands,
            pages,
            panels,
            settings,
            ..
        } = &mut self.contributes;
        for command in commands {
            visit(&mut command.title);
        }
        for page in pages {
            visit(&mut page.title);
        }
        for panel in panels {
            visit(&mut panel.title);
        }
        for setting in settings {
            visit(&mut setting.title);
            visit(&mut setting.description);
            visit(&mut setting.section);
            if let SettingKind::Choice { options, .. } = &mut setting.kind {
                for option in options {
                    visit(&mut option.title);
                }
            }
        }
    }
}
