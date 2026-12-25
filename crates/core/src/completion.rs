//! The rest of an address that someone begins to type.

use crate::query::{after_www, bare};

/// What stands in the address bar, if an address can begin like that.
#[derive(Clone)]
pub(crate) struct Typed {
    text: String,
    /// Where the name of the website begins in the text.
    start: usize,
}

/// What the address bar shows and opens instead.
pub(crate) struct Completion<Page> {
    /// Begins with exactly what the user typed.
    pub(crate) text: String,
    pub(crate) page: Page,
}

impl Typed {
    pub(crate) fn new(text: &str) -> Option<Self> {
        let start = text.len() - after_www(text).len();
        let is_possible = start < text.len() && !text.contains(char::is_whitespace);
        is_possible.then(|| Self {
            text: text.to_owned(),
            start,
        })
    }

    /// Without the scheme and `www`.
    pub(crate) fn rest(&self) -> &str {
        self.text.get(self.start..).unwrap_or_default()
    }

    /// The name of the website, if the user typed more than that.
    pub(crate) fn website(&self) -> Option<&str> {
        let (name, _) = self.rest().split_once(['/', '?', '#'])?;
        Some(name)
    }

    /// What the address goes on with, or none if it begins differently.
    pub(crate) fn missing<'a>(&self, address: &'a str) -> Option<&'a str> {
        let (begun, missing) = bare(address).split_at_checked(self.rest().len())?;
        let fits = begun.eq_ignore_ascii_case(self.rest()) && self.has_scheme_of(address);
        fits.then_some(missing)
    }

    pub(crate) fn completed(&self, missing: &str) -> String {
        format!("{}{missing}", self.text)
    }

    /// Someone who types a scheme wants exactly that one.
    pub(crate) fn has_scheme_of(&self, address: &str) -> bool {
        let scheme = |text: &str| text.split_once("://").map(|(scheme, _)| scheme.to_owned());
        scheme(&self.text).is_none_or(|typed| {
            scheme(address).is_some_and(|scheme| scheme.eq_ignore_ascii_case(&typed))
        })
    }
}

/// The name of the website at this address without `www`, or none if it is no website.
pub(crate) fn website_name(address: &str) -> Option<&str> {
    if !address.starts_with("https://") && !address.starts_with("http://") {
        return None;
    }
    let name = after_www(address).split(['/', '?', '#']).next()?;
    (!name.is_empty() && !name.contains('@')).then_some(name)
}

/// The start page of the website at this address.
pub(crate) fn start_page(address: &str) -> String {
    let start = address
        .split_once("://")
        .map_or(0, |(scheme, _)| scheme.len() + 3);
    let rest = address.get(start..).unwrap_or_default();
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    format!("{}{host}/", address.get(..start).unwrap_or_default())
}
