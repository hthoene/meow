//! The visits as the page with the history gets them.

use std::{collections::HashMap, sync::Arc};

use meow_ui_protocol::{ClosedPage, HistoryList, HistorySearch, PageAddress, PageVisit};

use super::{FormerTab, pages::Pages};

pub(super) fn find(pages: &Pages, search: &HistorySearch, closed: &[FormerTab]) -> HistoryList {
    let limit = usize::try_from(search.limit).unwrap_or(usize::MAX);
    let found = pages.find(&search.text.0, search.before, limit);
    let mut icons = Icons::default();
    let closed = closed.iter().map(|tab| {
        // After a restart, only the history knows the icon.
        let known = || {
            let page = pages.get(&tab.address)?;
            pages.icon_of(page).map(|icon| &**icon)
        };
        let icon = tab.icon.as_deref().or_else(known);
        ClosedPage {
            id: tab.id,
            page: PageVisit {
                url: PageAddress(tab.address.clone()),
                title: tab.title.clone(),
                icon: icon.map(|icon| icons.add(icon)),
                at: tab.at.0,
            },
        }
    });
    let closed = closed.collect();
    let visits = found.visits.iter().map(|(page, at)| PageVisit {
        url: PageAddress(page.address.to_string()),
        title: page.title.to_string(),
        icon: pages.icon_of(page).map(|icon| icons.add(icon)),
        at: *at,
    });
    HistoryList {
        number: search.number,
        visits: visits.collect(),
        closed,
        next: found.next,
        icons: icons.list,
    }
}

/// The icons of an answer, each one once.
#[derive(Default)]
struct Icons {
    list: Vec<String>,
    known: HashMap<Arc<str>, u32>,
}

impl Icons {
    fn add(&mut self, icon: &str) -> u32 {
        if let Some(known) = self.known.get(icon) {
            return *known;
        }
        let position = u32::try_from(self.list.len()).unwrap_or(u32::MAX);
        self.list.push(icon.to_owned());
        self.known.insert(Arc::from(icon), position);
        position
    }
}
