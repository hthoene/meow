//! When the user was away, so that a night or a weekend does not make every tab old.

use meow_module_api::tabs::Timestamp;
use serde::{Deserialize, Serialize};

pub(crate) const MINUTE: u64 = 60 * 1000;
pub(crate) const HOUR: u64 = 60 * MINUTE;
pub(crate) const DAY: u64 = 24 * HOUR;

/// Someone who reads a page does nothing else for a while. Longer ones are breaks.
pub(crate) const SHORTEST_BREAK: u64 = 30 * MINUTE;
/// What counts of each time without any use if tabs close within a day. Shorter ones are not remembered.
pub(crate) const SHORT_BREAK: u64 = 5 * MINUTE;
/// Enough for months.
const MAX_BREAKS: usize = 1000;

/// A time without any use of Meow, in milliseconds since 1970.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Break {
    from: u64,
    to: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Activity {
    /// When the user did something last. Zero if that is not known.
    last: u64,
    breaks: Vec<Break>,
}

impl Activity {
    pub(crate) fn is_known(&self) -> bool {
        self.last > 0
    }

    /// Returns whether this ends a break.
    pub(crate) fn note(&mut self, now: Timestamp) -> bool {
        let from = self.last;
        let length = now.0.saturating_sub(from);
        let was_known = self.is_known();
        if was_known && length > SHORT_BREAK {
            self.breaks.push(Break { from, to: now.0 });
            self.forget_surplus();
        }
        self.last = self.last.max(now.0);
        was_known && length > SHORTEST_BREAK
    }

    /// Nights and weekends matter for months, short ones only for a while.
    fn forget_surplus(&mut self) {
        if self.breaks.len() > MAX_BREAKS {
            let is_short = |rest: &Break| rest.to - rest.from <= SHORTEST_BREAK;
            let oldest = self.breaks.iter().position(is_short).unwrap_or_default();
            self.breaks.remove(oldest);
        }
    }

    /// The time since then in milliseconds. Of each break, no more than `limit` counts.
    pub(crate) fn age(&self, since: Timestamp, now: Timestamp, limit: u64) -> u64 {
        let breaks = self
            .breaks
            .iter()
            .rev()
            .take_while(|rest| rest.to > since.0);
        let not_counted = breaks.map(|rest| {
            let length = rest.to - rest.from.max(since.0);
            length.saturating_sub(limit)
        });
        let not_counted: u64 = not_counted.sum();
        now.0.saturating_sub(since.0).saturating_sub(not_counted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Friday, 9 o'clock, as a day zero.
    const FRIDAY: u64 = 9 * HOUR;
    const NIGHT: u64 = 16 * HOUR;

    /// The user does something every ten minutes on these days from 9 to 18 o'clock.
    fn activity(days: &[u64]) -> Activity {
        let mut activity = Activity::default();
        for day in days {
            for step in 0..=54 {
                activity.note(Timestamp(FRIDAY + day * DAY + step * 10 * MINUTE));
            }
        }
        activity
    }

    #[test]
    fn a_weekend_counts_like_one_night() {
        let mut activity = activity(&[0]);
        let evening = Timestamp(FRIDAY + 9 * HOUR);
        let monday = Timestamp(FRIDAY + 3 * DAY);
        activity.note(monday);
        assert_eq!(activity.age(evening, monday, NIGHT), 16 * HOUR);
        // A tab from Friday noon is one hour short of a day.
        let noon = Timestamp(FRIDAY + 2 * HOUR);
        assert_eq!(activity.age(noon, monday, NIGHT), 23 * HOUR);
    }

    #[test]
    fn usual_days_count_in_full() {
        let activity = activity(&[0, 1, 2]);
        let evening = FRIDAY + 2 * DAY + 9 * HOUR;
        let age = activity.age(Timestamp(evening - DAY), Timestamp(evening), NIGHT);
        assert_eq!(age, DAY);
    }

    #[test]
    fn a_break_that_began_before_only_counts_from_then_on() {
        let mut activity = Activity::default();
        activity.note(Timestamp(HOUR));
        activity.note(Timestamp(11 * HOUR));
        let age = |since, limit| activity.age(Timestamp(since * HOUR), Timestamp(12 * HOUR), limit);
        assert_eq!(age(9, HOUR), 2 * HOUR);
        assert_eq!(age(0, HOUR), 3 * HOUR);
        assert_eq!(age(11, HOUR), HOUR);
    }

    #[test]
    fn breaks_hardly_count_with_a_short_limit() {
        let mut activity = Activity::default();
        for minute in [1, 2, 27, 28, 90, 91] {
            activity.note(Timestamp(minute * MINUTE));
        }
        let age = activity.age(Timestamp(MINUTE), Timestamp(91 * MINUTE), SHORT_BREAK);
        assert_eq!(age, 13 * MINUTE);
    }

    #[test]
    fn only_short_breaks_are_forgotten_for_new_ones() {
        let mut activity = Activity::default();
        activity.note(Timestamp(HOUR));
        activity.note(Timestamp(10 * HOUR));
        for step in 1..=2 * MAX_BREAKS as u64 {
            activity.note(Timestamp(10 * HOUR + step * 10 * MINUTE));
        }
        assert_eq!(activity.breaks.len(), MAX_BREAKS);
        assert_eq!(activity.breaks[0].from, HOUR);
    }

    #[test]
    fn reading_is_no_break_and_a_wrong_clock_no_problem() {
        let mut activity = Activity::default();
        activity.note(Timestamp(HOUR));
        assert!(!activity.note(Timestamp(HOUR + SHORTEST_BREAK)));
        assert!(!activity.note(Timestamp(0)));
        let age = activity.age(Timestamp(2 * HOUR), Timestamp(HOUR), HOUR);
        assert_eq!(age, 0);
    }
}
