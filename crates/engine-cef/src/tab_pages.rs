//! The pages that a tab can return to.

use std::{cell::RefCell, rc};

use cef::{
    CefString, ImplBrowser, ImplBrowserHost, ImplNavigationEntry, ImplNavigationEntryVisitor,
    NavigationEntry, NavigationEntryVisitor, WrapNavigationEntryVisitor, rc::Rc,
    wrap_navigation_entry_visitor,
};
use meow_core::{TabId, TabPage, TabPages};

use crate::state::State;

wrap_navigation_entry_visitor! {
    struct Collect {
        pages: rc::Rc<RefCell<TabPages>>,
    }

    impl NavigationEntryVisitor {
        fn visit(
            &self,
            entry: Option<&mut NavigationEntry>,
            current: i32,
            index: i32,
            _total: i32,
        ) -> i32 {
            let Some(entry) = entry else { return 0 };
            let mut pages = self.pages.borrow_mut();
            pages.all.push(TabPage {
                address: CefString::from(&entry.url()).to_string(),
                title: CefString::from(&entry.title()).to_string(),
            });
            if current != 0 {
                pages.current = u32::try_from(index).unwrap_or_default();
            }
            1
        }
    }
}

impl State {
    pub(crate) fn tab_pages(&self, tab: TabId) -> TabPages {
        let pages = rc::Rc::new(RefCell::new(TabPages::default()));
        if let Some(host) = self.tab_browser(tab).and_then(|browser| browser.host()) {
            // On this thread, CEF calls the visitor before it returns.
            host.navigation_entries(Some(&mut Collect::new(rc::Rc::clone(&pages))), 0);
        }
        pages.take()
    }
}
