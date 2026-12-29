//! What the official index of the builds offers. Meow does not load these builds, but its own ones follow
//! them.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::TARGETS;

pub(super) const ADDRESS: &str = "https://cef-builds.spotifycdn.com/index.json";

/// Every fourth version of Chromium is an Extended one, which gets security fixes for the longest.
const EXTENDED_CYCLE: u32 = 4;

/// The builds of all operating systems and processors, by the name in `Target::download`.
#[derive(Debug, Deserialize)]
#[serde(transparent)]
pub(super) struct Index(BTreeMap<String, Platform>);

#[derive(Debug, Deserialize)]
struct Platform {
    versions: Vec<Build>,
}

#[derive(Debug, Deserialize)]
struct Build {
    cef_version: String,
    channel: String,
}

/// The number of a build, for example 156.0.35, whose first part is the branch. Behind it follows the
/// number of Meow's own build, which is zero for official ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Number([u32; 3], u32);

impl Number {
    /// Reads a version like `156.0.35+gee5e2fa+chromium-156.0.8078.149+meow.1`.
    pub(super) fn parse(version: &str) -> Option<Self> {
        let (official, own) = match version.split_once("+meow.") {
            Some((official, own)) => (official, own.parse().ok()?),
            None => (version, 0),
        };
        let mut parts = official.split('+').next()?.split('.').map(str::parse);
        let mut next = || parts.next()?.ok();
        let number = Self([next()?, next()?, next()?], own);
        parts.next().is_none().then_some(number)
    }

    pub(super) fn branch(self) -> u32 {
        self.0[0]
    }
}

impl Index {
    /// The newest stable build of the same branch, if it is newer than the current one.
    pub(super) fn update(&self, current: Number) -> Option<&str> {
        self.newest(|number| number.branch() == current.branch() && number > current)
    }

    /// The newest build of the newest Extended branch after the current one. It counts once all
    /// platforms have it.
    pub(super) fn extended_branch(&self, current: Number) -> Option<&str> {
        self.newest(|number| {
            number.branch() > current.branch() && number.branch().is_multiple_of(EXTENDED_CYCLE)
        })
        .filter(|version| {
            TARGETS
                .iter()
                .all(|target| self.stable(target.download).any(|build| build == *version))
        })
    }

    /// The newest stable build of any platform that fits.
    fn newest(&self, fits: impl Fn(Number) -> bool) -> Option<&str> {
        TARGETS
            .iter()
            .flat_map(|target| self.stable(target.download))
            .filter_map(|version| Some((Number::parse(version)?, version)))
            .filter(|(number, _)| fits(*number))
            .max()
            .map(|(_, version)| version)
    }

    fn stable(&self, platform: &str) -> impl Iterator<Item = &str> {
        self.0
            .get(platform)
            .into_iter()
            .flat_map(|platform| &platform.versions)
            .filter(|build| build.channel == "stable")
            .map(|build| build.cef_version.as_str())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const NEWEST: &str = "156.0.35+gee5e2fa+chromium-156.0.8078.149";

    /// A shortened copy of the real index.
    pub(in crate::cef) fn recorded() -> Index {
        serde_json::from_str(include_str!("../../fixtures/cef/index.json")).unwrap()
    }

    fn number(version: &str) -> Number {
        Number::parse(version).unwrap()
    }

    fn builds<'a>(index: &'a mut Index, platform: &str) -> &'a mut Vec<Build> {
        &mut index.0.get_mut(platform).unwrap().versions
    }

    /// Makes the recorded beta of the next Extended branch a stable build.
    fn publish_extended_branch(index: &mut Index) {
        for platform in index.0.values_mut() {
            for build in &mut platform.versions {
                build.channel = "stable".to_owned();
            }
        }
    }

    #[test]
    fn numbers_are_compared_by_value() {
        assert!(number("156.0.35+g1+chromium-1") > number("156.0.9+g2+chromium-2"));
        assert!(number("156.0.35+g1+chromium-1+meow.1") > number("156.0.35+g1+chromium-1"));
        assert!(number("156.0.35+g1+meow.10") > number("156.0.35+g1+meow.9"));
        assert!(number("156.0.36+g1+chromium-1") > number("156.0.35+g1+chromium-1+meow.2"));
        assert_eq!(Number::parse("156.0"), None);
        assert_eq!(Number::parse("156.0.35.1"), None);
        assert_eq!(Number::parse("156.0.35+meow.x"), None);
        assert_eq!(Number::parse("3.2623.1401.gb90a3be"), None);
    }

    #[test]
    fn the_newest_stable_build_of_the_branch_is_offered() {
        let index = recorded();
        assert_eq!(index.update(number("156.0.30")), Some(NEWEST));
    }

    #[test]
    fn the_current_and_older_builds_are_no_update() {
        let index = recorded();
        assert_eq!(index.update(number(NEWEST)), None);
        assert_eq!(index.update(number(&format!("{NEWEST}+meow.1"))), None);
        assert_eq!(index.update(number("156.0.36")), None);
    }

    #[test]
    fn a_beta_build_is_never_offered() {
        let index = recorded();
        assert_eq!(index.update(number("160.0.0")), None);
        assert_eq!(index.extended_branch(number(NEWEST)), None);
    }

    #[test]
    fn a_new_extended_branch_is_found_once_it_is_stable_everywhere() {
        let mut index = recorded();
        publish_extended_branch(&mut index);
        let current = number(NEWEST);
        assert!(index.extended_branch(current).unwrap().starts_with("160."));
        assert_eq!(index.update(current), None);

        builds(&mut index, "linuxarm64").retain(|build| !build.cef_version.starts_with("160."));
        assert_eq!(index.extended_branch(current), None);
    }

    #[test]
    fn branches_between_two_extended_ones_are_skipped() {
        let index = recorded();
        assert_eq!(index.extended_branch(number("152.0.15")), Some(NEWEST));
        assert_eq!(index.extended_branch(number("156.0.0")), None);
    }
}
