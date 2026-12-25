//! The pages that a profile visited.
//!
//! Chromium has a history of its own for the colours of links and for extensions, but it only answers
//! to its own pages. This one stays in memory once it is loaded, so that a search is over before the
//! user types the next letter. Everything about it happens on a thread of its own.

mod file;
mod import;
mod list;
mod pages;
mod ranks;
mod searches;
mod sites;
mod worker;

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
};

use meow_files::Files;
use meow_module_api::tabs::Timestamp;
use meow_other_browsers::Page;
use meow_ui_protocol::{ClosedTabId, HistoryList, HistorySearch, TimeSpan};
use tracing::error;

use self::pages::Pages;
pub(crate) use self::worker::MAX_AGE_MILLISECONDS;
use crate::{
    Clock, WindowId,
    completion::{Completion, Typed},
    query::Query,
};

/// What private windows show, which have no history.
pub(crate) fn only_closed(search: &HistorySearch, closed: &[FormerTab]) -> HistoryList {
    list::find(&Pages::default(), search, closed)
}

/// The history of a profile, or nothing if that is for private windows.
#[derive(Default)]
pub(crate) struct History {
    connection: Option<Connection>,
}

struct Connection {
    requests: Option<Sender<Request>>,
    answers: Receiver<Answer>,
    is_loaded: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

pub(crate) enum Request {
    Learn(News),
    /// Loads the history, because questions about it will follow.
    Prepare,
    Suggest {
        window: WindowId,
        /// Comes back with the answer.
        number: u32,
        question: Question,
    },
    Find {
        window: WindowId,
        search: HistorySearch,
        /// Go in front of the visits.
        closed: Vec<FormerTab>,
    },
    /// Looks for the icons of these pages, which ends with [`Answer::Icons`].
    FindIcons {
        window: WindowId,
        addresses: Vec<String>,
    },
    Count {
        window: WindowId,
        span: TimeSpan,
        since: Timestamp,
    },
    /// Forgets the visits of a page, without those at the end of the time.
    Remove {
        address: String,
        since: Timestamp,
        until: Timestamp,
    },
    /// Forgets a suggestion completely, which ends with [`Answer::Forgotten`].
    Forget(Forgotten),
    /// Forgets all visits and searches from then on, which ends with [`Answer::Cleared`].
    Clear {
        since: Timestamp,
    },
    /// Adds what another browser knows, which ends with [`Answer::Imported`].
    Import(Vec<Page>),
}

/// What the history shall suggest something for.
pub(crate) struct Question {
    pub(crate) query: Query,
    /// If the address bar completes it.
    pub(crate) typed: Option<Typed>,
    /// The addresses of the bookmarks that begin like this.
    pub(crate) bookmarks: Vec<String>,
}

/// Something new, which gets no answer.
pub(crate) enum News {
    Visit {
        address: String,
        /// If it is known already.
        title: Option<String>,
        icon: Option<String>,
        /// If the page has the results of a search.
        terms: Option<String>,
        /// Whether the user typed the address that led there.
        is_typed: bool,
        at: Timestamp,
    },
    /// The user searched for something in the address bar.
    Search { terms: String, at: Timestamp },
    /// The page of the last visit has another title or icon than before.
    Describe {
        address: String,
        title: Option<String>,
        icon: Option<String>,
    },
}

/// Something that the address bar shall not suggest any more.
pub(crate) enum Forgotten {
    Page(String),
    /// Also the pages with its results.
    Search(String),
}

/// A closed tab as the page with the history shows it.
pub(crate) struct FormerTab {
    pub(crate) id: ClosedTabId,
    pub(crate) address: String,
    pub(crate) title: String,
    pub(crate) icon: Option<String>,
    pub(crate) at: Timestamp,
}

/// A page that fits to what the user types.
pub(crate) struct KnownPage {
    pub(crate) address: String,
    pub(crate) title: String,
    pub(crate) icon: Option<Arc<str>>,
}

/// What the history knows about the text in the address bar.
#[derive(Default)]
pub(crate) struct Suggested {
    pub(crate) pages: Vec<KnownPage>,
    /// What the user searched for before. Their pages with results are not among the others.
    pub(crate) searches: Vec<String>,
    pub(crate) completion: Option<Completion<KnownPage>>,
}

pub(crate) enum Answer {
    Suggested {
        window: WindowId,
        number: u32,
        suggested: Suggested,
    },
    Forgotten {
        /// The addresses and times of the visits.
        visits: Vec<(Arc<str>, Timestamp)>,
    },
    Found {
        window: WindowId,
        list: HistoryList,
    },
    Icons {
        window: WindowId,
        /// By the address of the page.
        icons: HashMap<String, Arc<str>>,
    },
    Counted {
        window: WindowId,
        span: TimeSpan,
        count: u32,
    },
    Cleared {
        is_complete: bool,
    },
    /// How many pages are new, and how many were known. None if they are not stored.
    Imported(Option<(u32, u32)>),
}

impl History {
    /// `wake` is called whenever there is a new answer.
    pub(crate) fn open(folder: Files, clock: Clock, wake: Box<dyn Fn() + Send>) -> Self {
        let (requests, received) = channel();
        let (answer, answers) = channel();
        let is_loaded = Arc::new(AtomicBool::new(false));
        let has_loaded = Arc::clone(&is_loaded);
        let thread = thread::spawn(move || {
            worker::run(folder, clock, &has_loaded, &received, |new| {
                // The profile may have closed.
                let _ = answer.send(new);
                wake();
            });
        });
        Self {
            connection: Some(Connection {
                requests: Some(requests),
                answers,
                is_loaded,
                thread: Some(thread),
            }),
        }
    }

    /// Returns false if there is no history.
    pub(crate) fn send(&self, request: Request) -> bool {
        let Some(connection) = &self.connection else {
            return false;
        };
        let requests = connection.requests.as_ref();
        let is_sent = requests.is_some_and(|requests| requests.send(request).is_ok());
        if !is_sent {
            error!("the history has ended");
        }
        is_sent
    }

    /// Whether answers come at once. Loading a very long history takes a moment.
    pub(crate) fn is_loaded(&self) -> bool {
        let mut connection = self.connection.iter();
        connection.any(|connection| connection.is_loaded.load(Ordering::Relaxed))
    }

    pub(crate) fn answers(&self) -> Vec<Answer> {
        let connection = self.connection.iter();
        connection
            .flat_map(|connection| connection.answers.try_iter())
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn wait(&self) -> Answer {
        self.connection.as_ref().unwrap().answers.recv().unwrap()
    }
}

/// Waits until everything is on the disk.
impl Drop for Connection {
    fn drop(&mut self) {
        self.requests = None;
        let ended = self.thread.take().map(JoinHandle::join);
        if ended.is_some_and(|ended| ended.is_err()) {
            error!("the history is not saved");
        }
    }
}

#[cfg(test)]
mod tests;
