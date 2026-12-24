//! The icons of the pages that a tab showed.
//!
//! Chromium keeps the last pages of a tab in memory and shows them again as they were. They do not report
//! their icon a second time, so the tab has to remember it.

use std::{collections::VecDeque, rc::Rc};

use meow_core::{TabChange, TabId};

use crate::{navigation::report, state::State, tab::Tab};

/// Chromium lets a tab return to no more pages either.
const MOST: usize = 50;

/// None if the page has no icon.
type Icon = Option<Rc<str>>;

/// A page at the time when it named its icon.
#[derive(Clone)]
pub(crate) struct IconPage {
    document: u64,
    address: String,
}

#[derive(Default)]
pub(crate) struct PageIcons {
    /// Counts the documents that the tab showed.
    document: u64,
    /// Whether the address of the current document is still unknown.
    is_replaced: bool,
    address: String,
    /// By address, the latest last. Neighbours of the same website share their icon.
    known: VecDeque<(String, Icon)>,
}

impl PageIcons {
    fn replace_document(&mut self) {
        self.document += 1;
        self.is_replaced = true;
    }

    /// Returns what is known about the icon if the tab shows another document now.
    fn arrive(&mut self, address: &str) -> Option<Icon> {
        let is_replaced = std::mem::take(&mut self.is_replaced);
        let icon = self.find(if is_replaced { address } else { &self.address });
        address.clone_into(&mut self.address);
        if is_replaced {
            return icon;
        }
        // The page only changed its address and keeps its icon.
        if let Some(icon) = icon {
            self.learn(address.to_owned(), icon);
        }
        None
    }

    fn current(&self) -> IconPage {
        IconPage {
            document: self.document,
            address: self.address.clone(),
        }
    }

    /// Returns whether the tab still shows this page.
    fn answer(&mut self, page: IconPage, icon: Icon) -> bool {
        let is_current = page.document == self.document && !self.is_replaced;
        let address = if is_current {
            self.address.clone()
        } else {
            page.address
        };
        let is_shown = is_current || (!self.is_replaced && address == self.address);
        self.learn(address, icon);
        is_shown
    }

    fn find(&self, address: &str) -> Option<Icon> {
        let mut known = self.known.iter();
        let (_, icon) = known.find(|(known, _)| known == address)?;
        Some(icon.clone())
    }

    fn learn(&mut self, address: String, icon: Icon) {
        self.known.retain(|(known, _)| *known != address);
        let last = self.known.back().map(|(_, icon)| icon.clone());
        let icon = last.filter(|last| *last == icon).unwrap_or(icon);
        self.known.push_back((address, icon));
        if self.known.len() > MOST {
            self.known.pop_front();
        }
    }
}

impl State {
    pub(crate) fn replace_icon_page(&self, tab: TabId) {
        self.with_tab(tab, |tab| tab.icons.replace_document());
    }

    /// Has to follow the report of the address, which removes the icon of the last website.
    pub(crate) fn restore_icon(&self, tab: TabId, address: &str) {
        let known = self.with_tab(tab, |tab| tab.icons.arrive(address));
        if let Some(icon) = known.flatten() {
            report(tab, change(icon));
        }
    }

    /// An error took the place of the page. It must not get the icon that the page had before.
    pub(crate) fn fail_icon_page(&self, tab: TabId, address: &str) {
        self.with_tab(tab, |tab| {
            tab.icons.replace_document();
            tab.icons.arrive(address);
        });
    }

    pub(crate) fn icon_page(&self, tab: TabId) -> Option<IconPage> {
        self.with_tab(tab, |tab| tab.icons.current())
    }

    /// The tab may have gone on to another page while the icon loaded.
    pub(crate) fn show_icon(&self, tab: TabId, page: IconPage, icon: Option<String>) {
        let icon = icon.map(Rc::from);
        let answer = |tab: &mut Tab| tab.icons.answer(page, Icon::clone(&icon));
        if self.with_tab(tab, answer) == Some(true) {
            report(tab, change(icon));
        }
    }
}

fn change(icon: Icon) -> TabChange {
    TabChange::Icon(icon.map(|icon| icon.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCS: &str = "https://docs.example/";
    const SHOP: &str = "https://shop.example/";

    fn icon(name: Option<&str>) -> Icon {
        name.map(Rc::from)
    }

    fn open(icons: &mut PageIcons, address: &str) -> Option<Icon> {
        icons.replace_document();
        icons.arrive(address)
    }

    #[test]
    fn a_page_that_comes_back_has_its_icon_again() {
        let mut icons = PageIcons::default();
        assert_eq!(open(&mut icons, DOCS), None);
        assert!(icons.answer(icons.current(), icon(Some("docs"))));
        // The same document under another address.
        assert_eq!(icons.arrive("https://docs.example/#part"), None);
        assert_eq!(open(&mut icons, SHOP), None);
        assert!(icons.answer(icons.current(), None));
        assert_eq!(
            open(&mut icons, "https://docs.example/#part"),
            Some(icon(Some("docs")))
        );
        assert_eq!(open(&mut icons, SHOP), Some(None));
        assert_eq!(open(&mut icons, DOCS), Some(icon(Some("docs"))));
    }

    #[test]
    fn a_late_icon_belongs_to_the_page_that_named_it() {
        let mut icons = PageIcons::default();
        open(&mut icons, DOCS);
        let docs = icons.current();
        icons.replace_document();
        assert!(!icons.answer(docs.clone(), icon(Some("old"))));
        assert_eq!(icons.arrive(SHOP), None);
        assert!(!icons.answer(docs.clone(), icon(Some("docs"))));
        assert_eq!(open(&mut icons, DOCS), Some(icon(Some("docs"))));
        // The page is back before its icon is there.
        assert!(icons.answer(docs, icon(Some("new"))));
    }
}
