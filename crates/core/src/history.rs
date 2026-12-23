//! The pages that a profile visited.
//!
//! Chromium has a history of its own for the colours of links and for extensions, but it only answers
//! to its own pages. This one stays in memory once it is loaded, so that a search is over before the
//! user types the next letter. Everything about it happens on a thread of its own.

mod file;
mod pages;
mod worker;

use std::{
    sync::mpsc::{Receiver, Sender, channel},
    thread::{self, JoinHandle},
};

use meow_files::Files;
use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{ClosedTabId, HistoryList, HistorySearch, TimeSpan};
use tracing::error;

use self::pages::Pages;
use crate::{Clock, WindowId};

/// What a guest sees, who has no history.
pub(crate) fn only_closed(search: &HistorySearch, closed: &[FormerTab]) -> HistoryList {
    worker::find(&Pages::default(), search, closed)
}

/// The history of a profile, or nothing if it belongs to a guest.
#[derive(Default)]
pub(crate) struct History {
    connection: Option<Connection>,
}

struct Connection {
    requests: Option<Sender<Request>>,
    answers: Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
}

pub(crate) enum Request {
    Visit {
        address: String,
        /// If it is known already.
        title: Option<String>,
        icon: Option<String>,
        at: Timestamp,
    },
    /// The page of the last visit has another title or icon than before.
    Describe {
        address: String,
        title: Option<String>,
        icon: Option<String>,
    },
    Find {
        window: WindowId,
        search: HistorySearch,
        /// Go in front of the visits.
        closed: Vec<FormerTab>,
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
    /// Forgets all visits from then on, which ends with [`Answer::Cleared`].
    Clear { since: Timestamp },
}

/// A closed tab as the page with the history shows it.
pub(crate) struct FormerTab {
    pub(crate) id: ClosedTabId,
    pub(crate) address: String,
    pub(crate) title: String,
    pub(crate) icon: Option<String>,
    pub(crate) at: Timestamp,
}

pub(crate) enum Answer {
    Found {
        window: WindowId,
        list: HistoryList,
    },
    Counted {
        window: WindowId,
        span: TimeSpan,
        count: u32,
    },
    Cleared {
        is_complete: bool,
    },
}

impl History {
    /// `wake` is called whenever there is a new answer.
    pub(crate) fn open(folder: Files, clock: Clock, wake: Box<dyn Fn() + Send>) -> Self {
        let (requests, received) = channel();
        let (answer, answers) = channel();
        let thread = thread::spawn(move || {
            worker::run(folder, clock, &received, |new| {
                // The profile may have closed.
                let _ = answer.send(new);
                wake();
            });
        });
        Self {
            connection: Some(Connection {
                requests: Some(requests),
                answers,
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
