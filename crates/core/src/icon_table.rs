//! Stores the icon of a website once, however many entries of a file use it.

use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct IconTable<'a> {
    icons: Vec<String>,
    known: HashMap<&'a str, usize>,
}

impl<'a> IconTable<'a> {
    /// Returns the position of the icon.
    pub(crate) fn add(&mut self, icon: &'a str) -> usize {
        *self.known.entry(icon).or_insert_with(|| {
            self.icons.push(icon.to_owned());
            self.icons.len() - 1
        })
    }

    pub(crate) fn into_icons(self) -> Vec<String> {
        self.icons
    }
}
