//! Keeps the files current.

use std::{collections::HashMap, time::Duration};

use meow_module_api::{
    Context, LogLevel, Result,
    network::{FetchId, FetchRequest, FetchResponse, FetchResult},
    storage::Storage,
};

use crate::{
    check::{Rejection, check_list, check_pinned, header, hex_digest},
    options::{File, FileKind, Options},
    store::{self, Record},
};

/// Far more than any list needs. The largest known one has 7 MB.
const MAX_SIZE_BYTES: u64 = 32 * 1024 * 1024;
const RETRY: Duration = Duration::from_mins(30);
/// Leaves the first moments to the pages the user wants to see.
const SHORTEST_DELAY: Duration = Duration::from_secs(30);
/// After this time a list that lost most of its rules is believed.
const TRUST_SHRUNK_AFTER: Duration = Duration::from_hours(14 * 24);

/// Which files to ask for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Those without any stored copy.
    Missing,
    /// Those that were not checked for the update interval.
    Due,
    /// All.
    All,
}

/// Running downloads.
#[derive(Default)]
pub(crate) struct Updates {
    running: HashMap<FetchId, File>,
    has_failed: bool,
}

impl Updates {
    /// Asks for new versions. Results arrive as events and go to [`Self::finish`].
    pub(crate) fn start(
        &mut self,
        context: &Context,
        options: &Options,
        scope: Scope,
        now: u64,
    ) -> Result<()> {
        if self.running.is_empty() {
            self.has_failed = false;
        }
        for file in &options.files {
            let record = store::record(context.storage()?, &file.id)?;
            let wanted = match (&record, scope) {
                (None, _) => true,
                (Some(_), Scope::Missing) => false,
                (Some(record), Scope::Due) => {
                    remaining(file, record, options, now).is_some_and(|time| time.is_zero())
                }
                (Some(_), Scope::All) => !matches!(file.kind, FileKind::Pinned { .. }),
            };
            if !wanted || self.running.values().any(|running| running == file) {
                continue;
            }
            let mut request = FetchRequest::new(&*file.url).max_size(MAX_SIZE_BYTES);
            if let Some(etag) = record.and_then(|record| record.etag) {
                request = request.headers([("If-None-Match".to_owned(), etag)]);
            }
            match context.http()?.fetch(request) {
                Ok(id) => drop(self.running.insert(id, file.clone())),
                Err(error) => self.report(context, file, &error.kind()),
            }
        }
        Ok(())
    }

    /// Takes a result. Returns whether a file changed.
    pub(crate) fn finish(
        &mut self,
        context: &Context,
        result: &FetchResult,
        now: u64,
    ) -> Result<bool> {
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

    pub(crate) fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// Cancels downloads that `options` no longer need.
    pub(crate) fn keep_only(&mut self, context: &Context, options: &Options) {
        self.running.retain(|id, file| {
            let needed = options.files.contains(file);
            if !needed && let Ok(http) = context.http() {
                // If it is already finished, its result is ignored.
                let _ = http.cancel(*id);
            }
            needed
        });
    }

    /// Time until [`Self::start`] is worth calling again.
    pub(crate) fn next_check(
        &self,
        storage: &dyn Storage,
        options: &Options,
        now: u64,
    ) -> Result<Duration> {
        if self.has_failed {
            return Ok(RETRY.min(options.update_interval));
        }
        let mut next = options.update_interval;
        for file in &options.files {
            next = match store::record(storage, &file.id)? {
                Some(record) => {
                    remaining(file, &record, options, now).map_or(next, |time| time.min(next))
                }
                None => next.min(RETRY),
            };
        }
        Ok(next.max(SHORTEST_DELAY))
    }

    /// Logs a failure without the address, which can be one the user added.
    fn report(&mut self, context: &Context, file: &File, reason: &dyn std::fmt::Display) {
        self.has_failed = true;
        let name = if file.id.starts_with("custom-") {
            "an own list"
        } else {
            &file.id
        };
        context.log(LogLevel::Warn, &format!("{name} was not updated: {reason}"));
    }
}

/// Time until a file is due, or nothing if it never changes.
fn remaining(file: &File, record: &Record, options: &Options, now: u64) -> Option<Duration> {
    if matches!(file.kind, FileKind::Pinned { .. }) {
        return None;
    }
    // After the clock was set back, the age is unknown.
    let age = now.checked_sub(record.checked_at);
    Some(age.map_or(Duration::ZERO, |age| {
        options
            .update_interval
            .saturating_sub(Duration::from_secs(age))
    }))
}

/// Stores a response if it is a good copy. Returns whether the content changed.
fn accept(
    storage: &dyn Storage,
    file: &File,
    response: &FetchResponse,
    now: u64,
) -> Result<Result<bool, Rejection>> {
    let stored = store::record(storage, &file.id)?;
    if response.status == 304
        && let Some(stored) = stored
    {
        let checked = Record {
            checked_at: now,
            ..stored
        };
        store::save(storage, &file.id, &checked, None)?;
        return Ok(Ok(false));
    }
    let previous = stored.unwrap_or_default();
    let is_old = previous.changed_at + TRUST_SHRUNK_AFTER.as_secs() < now;
    let checked = match file.kind {
        FileKind::Rules { .. } => check_list(response, if is_old { 0 } else { previous.rules }),
        FileKind::Pinned { sha256 } => check_pinned(response, sha256).map(|()| 0),
    };
    let rules = match checked {
        Ok(rules) => rules,
        Err(rejection) => return Ok(Err(rejection)),
    };
    let record = Record {
        etag: header(response, "etag").map(str::to_owned),
        checked_at: now,
        changed_at: now,
        digest: hex_digest(&response.body),
        rules,
    };
    let has_changed = record.digest != previous.digest;
    store::save(storage, &file.id, &record, Some(&response.body))?;
    Ok(Ok(has_changed))
}

#[cfg(test)]
mod tests {
    use meow_module_api::testing::TestHost;

    use super::*;

    const DAY: u64 = 24 * 3600;

    fn options(kind: FileKind) -> Options {
        Options {
            hide_elements: true,
            allowed_sites: Vec::new(),
            custom_rules: Vec::new(),
            update_interval: Duration::from_secs(DAY),
            files: vec![File {
                id: "list".to_owned(),
                url: "https://lists.example/".to_owned(),
                kind,
            }],
        }
    }

    /// Seconds until the next check at the time `now`, if the list was checked at day 10.
    fn next_check(kind: FileKind, now: u64) -> u64 {
        let host = TestHost::new();
        let record = Record {
            checked_at: 10 * DAY,
            ..Record::default()
        };
        store::save(&host, "list", &record, None).unwrap();
        let next = Updates::default().next_check(&host, &options(kind), now);
        next.unwrap().as_secs()
    }

    #[test]
    fn a_list_is_checked_when_the_interval_is_over() {
        let list = FileKind::Rules { trusted: false };

        assert_eq!(next_check(list, 10 * DAY + 3600), DAY - 3600);
        assert_eq!(next_check(list, 12 * DAY), SHORTEST_DELAY.as_secs());
        // The clock was set back.
        assert_eq!(next_check(list, 9 * DAY), SHORTEST_DELAY.as_secs());
        assert_eq!(next_check(FileKind::Pinned { sha256: "" }, 12 * DAY), DAY);
    }

    #[test]
    fn a_list_that_lost_most_rules_is_believed_after_two_weeks() {
        let host = TestHost::new();
        let options = options(FileKind::Rules { trusted: false });
        let accept = |body: &str, day: u64| {
            let response = FetchResponse::new(200u16).body(body);
            accept(&host, &options.files[0], &response, day * DAY).unwrap()
        };

        assert_eq!(accept("a\nb\nc\nd\n", 1), Ok(true));
        assert_eq!(accept("a\nb\nc\nd\n", 1), Ok(false));
        assert_eq!(accept("a\n", 2), Err(Rejection::Shrunk));
        assert_eq!(accept("a\n", 20), Ok(true));
    }
}
