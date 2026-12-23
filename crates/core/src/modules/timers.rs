//! The timers of one module.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use super::allowance::Kept;

#[derive(Default)]
pub(crate) struct ModuleTimers {
    timers: Mutex<BTreeMap<String, Timer>>,
    /// Whether the thread of the module will look at the timers anyway.
    is_announced: AtomicBool,
}

struct Timer {
    due: Instant,
    interval: Option<Duration>,
    _kept: Kept,
}

impl ModuleTimers {
    pub(crate) fn set(&self, name: &str, now: Instant, delay: Duration, repeat: bool, kept: Kept) {
        // Without a pause, a repeating timer would keep a processor busy.
        let shortest = Duration::from_millis(1);
        let timer = Timer {
            due: now + delay,
            interval: repeat.then_some(delay.max(shortest)),
            _kept: kept,
        };
        self.timers().insert(name.to_owned(), timer);
    }

    pub(crate) fn clear(&self, name: &str) {
        self.timers().remove(name);
    }

    /// Whether the thread of the module has to be told about a change.
    pub(crate) fn announce(&self) -> bool {
        !self.is_announced.swap(true, Ordering::AcqRel)
    }

    /// Has to come before the timers are looked at.
    pub(crate) fn hear(&self) {
        self.is_announced.store(false, Ordering::Release);
    }

    pub(crate) fn next(&self) -> Option<Instant> {
        self.timers().values().map(|timer| timer.due).min()
    }

    /// Takes the timers that are due. Repeating ones start again.
    pub(crate) fn take_due(&self, now: Instant) -> Vec<String> {
        let mut due = Vec::new();
        self.timers().retain(|name, timer| {
            if timer.due > now {
                return true;
            }
            due.push(name.clone());
            timer.due = now + timer.interval.unwrap_or_default();
            timer.interval.is_some()
        });
        due
    }

    fn timers(&self) -> MutexGuard<'_, BTreeMap<String, Timer>> {
        self.timers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_repeating_timers_fire_again() {
        let timers = ModuleTimers::default();
        let start = Instant::now();
        let second = Duration::from_secs(1);
        timers.set("once", start, second, false, Kept::default());
        timers.set("often", start, second, true, Kept::default());

        assert!(timers.take_due(start).is_empty());
        assert_eq!(timers.next(), Some(start + second));
        assert_eq!(timers.take_due(start + second), ["often", "once"]);
        assert_eq!(timers.take_due(start + 2 * second), ["often"]);
        timers.clear("often");
        assert_eq!(timers.next(), None);
    }

    #[test]
    fn many_changes_are_announced_once() {
        let timers = ModuleTimers::default();
        assert!(timers.announce());
        assert!(!timers.announce());
        timers.hear();
        assert!(timers.announce());
    }
}
