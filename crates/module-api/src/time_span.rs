//! Lengths of time as the user enters them.

use std::{fmt, str::FromStr, time::Duration};

use serde::{Deserialize, Serialize};

use crate::error::Error;

names! {
    /// What a [`TimeSpan`] is counted in.
    pub enum TimeUnit {
        /// 60 seconds.
        Minutes = "m",
        /// 60 minutes.
        Hours = "h",
        /// 24 hours.
        Days = "d",
    }
}

impl TimeUnit {
    const fn minutes(self) -> u64 {
        match self {
            Self::Minutes => 1,
            Self::Hours => 60,
            Self::Days => 24 * 60,
        }
    }
}

/// A number with its unit, written as `30m`, `4h` or `1d`.
///
/// It keeps the unit the user chose, so `60m` and `1h` are different values of the same length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeSpan {
    count: u32,
    unit: TimeUnit,
}

impl TimeSpan {
    /// So many of this unit.
    pub const fn new(count: u32, unit: TimeUnit) -> Self {
        Self { count, unit }
    }

    /// The number.
    pub const fn count(self) -> u32 {
        self.count
    }

    /// The unit.
    pub const fn unit(self) -> TimeUnit {
        self.unit
    }

    /// The length.
    pub const fn duration(self) -> Duration {
        Duration::from_secs(self.minutes() * 60)
    }

    const fn minutes(self) -> u64 {
        self.count as u64 * self.unit.minutes()
    }
}

impl fmt::Display for TimeSpan {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.count, self.unit)
    }
}

impl From<TimeSpan> for String {
    fn from(span: TimeSpan) -> Self {
        span.to_string()
    }
}

impl TryFrom<String> for TimeSpan {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        text.parse()
    }
}

impl FromStr for TimeSpan {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let end = text.trim_start_matches(|digit: char| digit.is_ascii_digit());
        let count = text.strip_suffix(end).and_then(|count| count.parse().ok());
        let span = count
            .zip(TimeUnit::parse(end))
            .map(|(count, unit)| Self::new(count, unit));
        // Only one way to write a value, so that equal texts mean equal values.
        span.filter(|span| span.to_string() == text)
            .ok_or_else(|| Error::invalid("a time span looks like `30m`, `4h` or `1d`"))
    }
}

/// The units that a setting with these limits offers, each with its smallest and largest number.
///
/// They reach from the unit of `min` to the unit of `max`.
pub fn units_between(min: TimeSpan, max: TimeSpan) -> impl Iterator<Item = (TimeUnit, u32, u32)> {
    let sizes = min.unit.minutes()..=max.unit.minutes();
    let units = TimeUnit::ALL.iter().copied();
    units.filter_map(move |unit| {
        let size = unit.minutes();
        let least = u32::try_from(min.minutes().div_ceil(size)).ok()?;
        let most = u32::try_from(max.minutes() / size).unwrap_or(u32::MAX);
        (sizes.contains(&size) && least <= most).then_some((unit, least, most))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_span_has_one_way_to_be_written() {
        let span = TimeSpan::new(30, TimeUnit::Minutes);
        assert_eq!(span.to_string(), "30m");
        assert_eq!("30m".parse::<TimeSpan>().unwrap(), span);
        for wrong in [
            "",
            "m",
            "30",
            "030m",
            "+3h",
            "-3h",
            "3 h",
            "3w",
            "99999999999d",
        ] {
            assert!(wrong.parse::<TimeSpan>().is_err(), "{wrong}");
        }
    }

    #[test]
    fn limits_apply_in_every_unit_between_them() {
        let min = TimeSpan::new(90, TimeUnit::Minutes);
        let max = TimeSpan::new(2, TimeUnit::Days);
        let units: Vec<_> = units_between(min, max).collect();
        let expected = [
            (TimeUnit::Minutes, 90, 2880),
            (TimeUnit::Hours, 2, 48),
            (TimeUnit::Days, 1, 2),
        ];
        assert_eq!(units, expected);
    }
}
