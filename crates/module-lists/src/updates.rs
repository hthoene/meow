//! Keeps the files current.

use std::{
    borrow::Cow,
    collections::HashMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use meow_module_api::{
    Context, LogLevel, Result,
    network::{FetchId, FetchRequest, FetchResponse, FetchResult},
    storage::Storage,
};

use crate::{
    check::{Rejection, header, hex_digest},
    store::{self, Record},
};

/// A file that a module downloads and keeps current.
pub trait ListFile: Clone + PartialEq {
    /// Names the stored copy.
    fn id(&self) -> &str;

    fn address(&self) -> &str;

    /// What the log calls it. It must not reveal an address the user added.
    fn log_name(&self) -> &str {
        self.id()
    }

    /// Whether only one content is accepted, so that there are no newer versions.
    fn is_pinned(&self) -> bool {
        false
    }

    /// Checks a download and turns it into what is stored. `previous` is the number of entries of the
    /// copy in use, or 0 if this download may have any number.
    fn accept<'a>(
        &self,
        response: &'a FetchResponse,
        previous: usize,
    ) -> Result<Accepted<'a>, Rejection>;
}

/// A download that may replace the copy in use.
#[derive(Debug)]
pub struct Accepted<'a> {
    pub content: Cow<'a, [u8]>,
    /// Number of entries, 0 for files that are no list.
    pub entries: usize,
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// Far more than any list needs. The largest known one has 7 MB.
const MAX_SIZE_BYTES: u64 = 32 * 1024 * 1024;
const RETRY: Duration = Duration::from_mins(30);
/// Leaves the first moments to the pages the user wants to see.
const SHORTEST_DELAY: Duration = Duration::from_secs(30);
/// After this time a list that lost most of its rules is believed.
const TRUST_SHRUNK_AFTER: Duration = Duration::from_hours(14 * 24);

/// Which files to ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Those without any stored copy.
    Missing,
    /// Those that were not checked for the update interval.
    Due,
    /// All.
    All,
}

/// Running downloads.
#[expect(
    missing_debug_implementations,
    reason = "addresses the user added must not be printed"
)]
pub struct Updates<F> {
    running: HashMap<FetchId, F>,
    has_failed: bool,
}

impl<F> Default for Updates<F> {
    fn default() -> Self {
        Self {
            running: HashMap::new(),
            has_failed: false,
        }
    }
}

impl<F: ListFile> Updates<F> {
    /// Asks for new versions. Results arrive as events and go to [`Self::finish`].
    pub fn start(
        &mut self,
        context: &Context,
        files: &[F],
        interval: Duration,
        scope: Scope,
        now: u64,
    ) -> Result<()> {
        if self.running.is_empty() {
            self.has_failed = false;
        }
        for file in files {
            let record = store::record(context.storage()?, file.id())?;
            let wanted = match (&record, scope) {
                (None, _) => true,
                (Some(_), Scope::Missing) => false,
                (Some(record), Scope::Due) => {
                    remaining(file, record, interval, now).is_some_and(|time| time.is_zero())
                }
                (Some(_), Scope::All) => !file.is_pinned(),
            };
            if !wanted || self.running.values().any(|running| running == file) {
                continue;
            }
            let request = FetchRequest::new(file.address())
                .max_size(MAX_SIZE_BYTES)
                .headers(record.map_or_else(Vec::new, conditions));
            match context.http()?.fetch(request) {
                Ok(id) => drop(self.running.insert(id, file.clone())),
                Err(error) => self.report(context, file, &error.kind()),
            }
        }
        Ok(())
    }

    /// Takes a result. Returns whether a file changed.
    pub fn finish(&mut self, context: &Context, result: &FetchResult, now: u64) -> Result<bool> {
        let Some(file) = self.running.remove(&result.id) else {
            return Ok(false);
        };
        let response = match &result.outcome {
            Ok(response) => response,
            Err(error) => {
                self.report(context, &file, &error.kind());
                return Ok(false);
            }
        };
        match accept(context.storage()?, &file, response, now)? {
            Ok(changed) => Ok(changed),
            Err(rejection) => {
                self.report(context, &file, &rejection);
                Ok(false)
            }
        }
    }

    pub fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// Cancels downloads of all other files.
    pub fn keep_only(&mut self, context: &Context, files: &[F]) {
        self.running.retain(|id, file| {
            let needed = files.contains(file);
            if !needed && let Ok(http) = context.http() {
                // If it is already finished, its result is ignored.
                let _ = http.cancel(*id);
            }
            needed
        });
    }

    /// Time until [`Self::start`] is worth calling again.
    pub fn next_check(
        &self,
        storage: &dyn Storage,
        files: &[F],
        interval: Duration,
        now: u64,
    ) -> Result<Duration> {
        if self.has_failed {
            return Ok(RETRY.min(interval));
        }
        let mut next = interval;
        for file in files {
            next = match store::record(storage, file.id())? {
                Some(record) => {
                    remaining(file, &record, interval, now).map_or(next, |time| time.min(next))
                }
                None => next.min(RETRY),
            };
        }
        Ok(next.max(SHORTEST_DELAY))
    }

    fn report(&mut self, context: &Context, file: &F, reason: &dyn std::fmt::Display) {
        self.has_failed = true;
        let name = file.log_name();
        context.log(LogLevel::Warn, &format!("{name} was not updated: {reason}"));
    }
}

/// Lets the server answer that nothing changed.
fn conditions(record: Record) -> Vec<(String, String)> {
    let conditions = [
        ("If-None-Match", record.etag),
        ("If-Modified-Since", record.last_modified),
    ];
    let known = conditions.into_iter();
    known
        .filter_map(|(name, value)| Some((name.to_owned(), value?)))
        .collect()
}

/// Time until a file is due, or nothing if it never changes.
fn remaining<F: ListFile>(
    file: &F,
    record: &Record,
    interval: Duration,
    now: u64,
) -> Option<Duration> {
    if file.is_pinned() {
        return None;
    }
    // After the clock was set back, the age is unknown.
    let age = now.checked_sub(record.checked_at);
    Some(age.map_or(Duration::ZERO, |age| {
        interval.saturating_sub(Duration::from_secs(age))
    }))
}

/// Stores a response if it is a good copy. Returns whether the content changed.
fn accept<F: ListFile>(
    storage: &dyn Storage,
    file: &F,
    response: &FetchResponse,
    now: u64,
) -> Result<Result<bool, Rejection>> {
    let stored = store::record(storage, file.id())?;
    if response.status == 304
        && let Some(stored) = stored
    {
        let checked = Record {
            checked_at: now,
            ..stored
        };
        store::save(storage, file.id(), &checked, None)?;
        return Ok(Ok(false));
    }
    let previous = stored.unwrap_or_default();
    let is_old = previous.changed_at + TRUST_SHRUNK_AFTER.as_secs() < now;
    let accepted = match file.accept(response, if is_old { 0 } else { previous.entries }) {
        Ok(accepted) => accepted,
        Err(rejection) => return Ok(Err(rejection)),
    };
    let record = Record {
        etag: header(response, "etag").map(str::to_owned),
        last_modified: header(response, "last-modified").map(str::to_owned),
        checked_at: now,
        changed_at: now,
        digest: hex_digest(&response.body),
        entries: accepted.entries,
    };
    let has_changed = record.digest != previous.digest;
    store::save(
        storage,
        file.id(),
        &record,
        Some(accepted.content.into_owned()),
    )?;
    Ok(Ok(has_changed))
}

#[cfg(test)]
mod tests {
    use meow_module_api::testing::TestHost;

    use super::*;
    use crate::check::{check_entries, check_text};

    const DAY: u64 = 24 * 3600;

    #[derive(Clone, PartialEq)]
    struct Lines {
        is_pinned: bool,
    }

    impl ListFile for Lines {
        fn id(&self) -> &'static str {
            "list"
        }

        fn address(&self) -> &'static str {
            "https://lists.example/"
        }

        fn is_pinned(&self) -> bool {
            self.is_pinned
        }

        fn accept<'a>(
            &self,
            response: &'a FetchResponse,
            previous: usize,
        ) -> Result<Accepted<'a>, Rejection> {
            let text = check_text(response)?;
            Ok(Accepted {
                content: text.as_bytes().into(),
                entries: check_entries(text.lines().count(), previous)?,
            })
        }
    }

    /// Seconds until the next check at the time `now`, if the list was checked at day 10.
    fn next_check(is_pinned: bool, now: u64) -> u64 {
        let host = TestHost::new();
        let record = Record {
            checked_at: 10 * DAY,
            ..Record::default()
        };
        store::save(&host, "list", &record, None).unwrap();
        let interval = Duration::from_secs(DAY);
        let next = Updates::default().next_check(&host, &[Lines { is_pinned }], interval, now);
        next.unwrap().as_secs()
    }

    #[test]
    fn a_list_is_checked_when_the_interval_is_over() {
        assert_eq!(next_check(false, 10 * DAY + 3600), DAY - 3600);
        assert_eq!(next_check(false, 12 * DAY), SHORTEST_DELAY.as_secs());
        // The clock was set back.
        assert_eq!(next_check(false, 9 * DAY), SHORTEST_DELAY.as_secs());
        assert_eq!(next_check(true, 12 * DAY), DAY);
    }

    #[test]
    fn a_list_that_lost_most_entries_is_believed_after_two_weeks() {
        let host = TestHost::new();
        let accept = |body: &str, day: u64| {
            let response = FetchResponse::new(200u16).body(body);
            accept(&host, &Lines { is_pinned: false }, &response, day * DAY).unwrap()
        };

        assert_eq!(accept("a\nb\nc\nd\n", 1), Ok(true));
        assert_eq!(accept("a\nb\nc\nd\n", 1), Ok(false));
        assert_eq!(accept("a\n", 2), Err(Rejection::Shrunk));
        assert_eq!(accept("a\n", 20), Ok(true));
    }

    #[test]
    fn the_server_learns_which_version_is_there() {
        let host = TestHost::new();
        let headers = vec![("Last-Modified".to_owned(), "yesterday".to_owned())];
        let response = FetchResponse::new(200u16).body("a\n").headers(headers);
        let accepted = accept(&host, &Lines { is_pinned: false }, &response, DAY).unwrap();
        assert_eq!(accepted, Ok(true));

        let record = store::record(&host, "list").unwrap().unwrap();

        let expected = ("If-Modified-Since".to_owned(), "yesterday".to_owned());
        assert_eq!(conditions(record), [expected]);
    }
}
