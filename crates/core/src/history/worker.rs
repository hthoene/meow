//! What happens on the thread of the history.

use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

use meow_files::Files;
use meow_ui_protocol::{ClosedPage, HistoryList, HistorySearch, PageAddress, PageVisit};
use tracing::warn;

use super::{
    Answer, FormerTab, Request,
    file::{self, Record, icon_number},
    pages::Pages,
};
use crate::Clock;

/// How long visits are collected before they are stored.
const DELAY: Duration = Duration::from_secs(3);
/// Chromium also forgets visits after 90 days.
const MAX_AGE_MILLISECONDS: u64 = 90 * 24 * 60 * 60 * 1000;
/// How many lines a file may have that say nothing new.
const MAX_WASTE: usize = 500;

/// Works until nobody can send requests any more.
pub(super) fn run(
    folder: Files,
    clock: Clock,
    requests: &Receiver<Request>,
    answer: impl Fn(Answer),
) {
    let mut worker = Worker {
        folder,
        clock,
        pages: None,
        unsaved: Vec::new(),
        is_outdated: false,
        has_failed: false,
    };
    let mut save_at: Option<Instant> = None;
    loop {
        let request = match save_at {
            Some(at) => requests.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => requests.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match request {
            Ok(request) => {
                if let Some(new) = worker.answer(request) {
                    answer(new);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                worker.save();
                // By now, nothing else is as urgent as in the first seconds.
                worker.load();
                save_at = None;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if worker.has_changes() {
            save_at.get_or_insert_with(|| Instant::now() + DELAY);
        }
    }
    worker.save();
}

struct Worker {
    folder: Files,
    clock: Clock,
    /// None until something needs it. Visits can be stored without it.
    pages: Option<Pages>,
    /// Lines that are not in the file yet.
    unsaved: Vec<u8>,
    /// The file still contains what was removed.
    is_outdated: bool,
    /// The user need not read about the same problem all the time.
    has_failed: bool,
}

impl Worker {
    fn answer(&mut self, request: Request) -> Option<Answer> {
        match request {
            Request::Visit {
                address,
                title,
                icon,
                at,
            } => {
                self.learn(&address, title.as_deref(), icon.as_deref(), vec![at.0]);
                None
            }
            Request::Describe {
                address,
                title,
                icon,
            } => {
                self.learn(&address, title.as_deref(), icon.as_deref(), Vec::new());
                None
            }
            Request::Find {
                window,
                search,
                closed,
            } => {
                self.load();
                let pages = self.pages.as_ref();
                let list = pages.map_or_else(
                    || find(&Pages::default(), &search, &closed),
                    |pages| find(pages, &search, &closed),
                );
                Some(Answer::Found { window, list })
            }
            Request::Count {
                window,
                span,
                since,
            } => {
                self.load();
                let count = self.pages.as_ref().map_or(0, |pages| pages.count(since.0));
                let count = u32::try_from(count).unwrap_or(u32::MAX);
                Some(Answer::Counted {
                    window,
                    span,
                    count,
                })
            }
            Request::Remove {
                address,
                since,
                until,
            } => {
                self.remove(Some(&address), since.0, until.0);
                None
            }
            Request::Clear { since } => {
                let is_complete = self.remove(None, since.0, u64::MAX);
                Some(Answer::Cleared { is_complete })
            }
        }
    }

    fn learn(&mut self, address: &str, title: Option<&str>, icon: Option<&str>, visits: Vec<u64>) {
        let number = icon.map(icon_number);
        if let (Some(number), Some(image)) = (number, icon) {
            let pages = self.pages.as_ref();
            if !pages.is_some_and(|pages| pages.has_icon(number)) {
                self.add(&Record::image(number, image));
            }
        }
        self.add(&Record {
            url: Cow::Borrowed(address),
            title: title.map(Cow::Borrowed),
            visits,
            icon: number,
            image: None,
        });
    }

    fn add(&mut self, record: &Record<'_>) {
        record.write(&mut self.unsaved);
        if let Some(pages) = &mut self.pages {
            pages.apply(record);
        }
    }

    /// Returns whether everything from this time is gone, also from the file.
    fn remove(&mut self, address: Option<&str>, since: u64, until: u64) -> bool {
        self.load();
        if self.pages.is_none() && address.is_none() && since == 0 {
            // Then it does not matter what is in the file.
            self.pages = Some(Pages::default());
            self.is_outdated = true;
        }
        let Some(pages) = &mut self.pages else {
            return false;
        };
        if pages.remove(address, since, until) {
            self.is_outdated = true;
        }
        self.save();
        !self.is_outdated
    }

    fn has_changes(&self) -> bool {
        self.is_outdated || !self.unsaved.is_empty()
    }

    fn save(&mut self) {
        let result = match &self.pages {
            Some(pages) if self.is_outdated => file::replace(&self.folder, &pages.write()),
            _ if self.unsaved.is_empty() => return,
            _ => file::append(&self.folder, &self.unsaved),
        };
        match result {
            Ok(()) => {
                self.unsaved.clear();
                self.is_outdated = false;
                self.has_failed = false;
            }
            Err(cause) => {
                if !self.has_failed {
                    warn!(kind = ?cause.kind(), "cannot save the history");
                }
                self.has_failed = true;
            }
        }
    }

    fn load(&mut self) {
        if self.pages.is_some() {
            return;
        }
        let content = match file::read(&self.folder) {
            Ok(content) => content,
            Err(cause) => {
                warn!(kind = ?cause.kind(), "cannot read the history");
                return;
            }
        };
        let mut pages = Pages::default();
        let mut line_count = 0;
        for record in file::lines(&content).chain(file::lines(&self.unsaved)) {
            line_count += 1;
            if let Some(record) = record {
                pages.apply(&record);
            }
        }
        let oldest = (self.clock)().0.saturating_sub(MAX_AGE_MILLISECONDS);
        let is_expired = pages.remove(None, 0, oldest);
        self.is_outdated = is_expired || line_count > 2 * pages.line_count() + MAX_WASTE;
        self.pages = Some(pages);
    }
}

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
