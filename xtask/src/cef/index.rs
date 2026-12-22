//! What the index of the builds offers.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{TARGETS, Target};

/// Every fourth version of Chromium is an Extended one, which gets security fixes for the longest.
const EXTENDED_CYCLE: u32 = 4;

/// The downloads of all operating systems and processors, by the name in `Target::download`.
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
    files: Vec<File>,
}

#[derive(Debug, Deserialize)]
struct File {
    name: String,
    sha1: String,
}

/// The number of a build, for example 156.0.35. The first part is the branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Number([u32; 3]);

impl Number {
    /// Reads the start of a version like `156.0.35+gee5e2fa+chromium-156.0.8078.149`.
    pub(super) fn parse(version: &str) -> Option<Self> {
        let mut parts = version.split('+').next()?.split('.').map(str::parse);
        let mut next = || parts.next()?.ok();
        let number = Self([next()?, next()?, next()?]);
        parts.next().is_none().then_some(number)
    }

    pub(super) fn branch(self) -> u32 {
        self.0[0]
    }
}

/// A stable build and what the index has of it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Release<'a> {
    pub(super) version: &'a str,
    /// The name of each platform with the checksum of its archive.
    pub(super) checksums: Vec<(&'static str, &'a str)>,
    /// The platforms whose archive is not there yet.
    pub(super) missing: Vec<&'static str>,
}

impl Index {
    /// The newest build of the same branch, if it is newer than the current one.
    pub(super) fn update(&self, current: Number) -> Option<Release<'_>> {
        self.newest(|number| number.branch() == current.branch() && number > current)
    }

    /// The newest build of the newest Extended branch after the current one. It counts once all
    /// platforms have it.
    pub(super) fn extended_branch(&self, current: Number) -> Option<Release<'_>> {
        self.newest(|number| {
            number.branch() > current.branch() && number.branch().is_multiple_of(EXTENDED_CYCLE)
        })
        .filter(|release| release.missing.is_empty())
    }

    /// The newest stable build of any platform that fits.
    fn newest(&self, fits: impl Fn(Number) -> bool) -> Option<Release<'_>> {
        let (_, version) = TARGETS
            .iter()
            .flat_map(|target| self.stable(target))
            .filter_map(|build| Some((Number::parse(&build.cef_version)?, &*build.cef_version)))
            .filter(|(number, _)| fits(*number))
            .max()?;
        let mut release = Release {
            version,
            checksums: Vec::new(),
            missing: Vec::new(),
        };
        for target in &TARGETS {
            match self.checksum(target, version) {
                Some(checksum) => release.checksums.push((target.download, checksum)),
                None => release.missing.push(target.download),
            }
        }
        Some(release)
    }

    fn checksum(&self, target: &Target, version: &str) -> Option<&str> {
        let name = format!("{}.tar.xz", target.archive_name(version));
        self.stable(target)
            .filter(|build| build.cef_version == version)
            .flat_map(|build| &build.files)
            .find(|file| file.name == name)
            .map(|file| file.sha1.as_str())
    }

    fn stable(&self, target: &Target) -> impl Iterator<Item = &Build> {
        self.0
            .get(target.download)
            .into_iter()
            .flat_map(|platform| &platform.versions)
            .filter(|build| build.channel == "stable")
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
                for file in &mut build.files {
                    file.name = file.name.replace("_beta", "");
                }
            }
        }
    }

    #[test]
    fn numbers_are_compared_by_value() {
        assert!(number("156.0.35+g1+chromium-1") > number("156.0.9+g2+chromium-2"));
        assert_eq!(Number::parse("156.0"), None);
        assert_eq!(Number::parse("156.0.35.1"), None);
        assert_eq!(Number::parse("3.2623.1401.gb90a3be"), None);
    }

    #[test]
    fn the_newest_stable_build_of_the_branch_is_offered() {
        let index = recorded();
        let release = index.update(number("156.0.30")).unwrap();
        assert_eq!(release.version, NEWEST);
        assert_eq!(release.missing, [""; 0]);
        let platforms: Vec<_> = release.checksums.iter().map(|(name, _)| *name).collect();
        assert_eq!(platforms, TARGETS.map(|target| target.download));
        assert!(release.checksums.iter().all(|(_, sum)| sum.len() == 40));
    }

    #[test]
    fn the_current_and_older_builds_are_no_update() {
        let index = recorded();
        assert_eq!(index.update(number(NEWEST)), None);
        assert_eq!(index.update(number("156.0.36")), None);
    }

    #[test]
    fn a_beta_build_is_never_offered() {
        let index = recorded();
        assert_eq!(index.update(number("160.0.0")), None);
        assert_eq!(index.extended_branch(number(NEWEST)), None);
    }

    #[test]
    fn a_platform_without_the_newest_build_is_missing() {
        let mut index = recorded();
        builds(&mut index, "macosarm64").retain(|build| build.cef_version != NEWEST);
        for build in builds(&mut index, "windows64") {
            build.files.retain(|file| !file.name.contains("_minimal"));
        }
        let release = index.update(number("156.0.34")).unwrap();
        assert_eq!(release.version, NEWEST);
        assert_eq!(release.missing, ["windows64", "macosarm64"]);
    }

    #[test]
    fn a_new_extended_branch_is_found_once_it_is_stable_everywhere() {
        let mut index = recorded();
        publish_extended_branch(&mut index);
        let current = number(NEWEST);
        let release = index.extended_branch(current).unwrap();
        assert!(release.version.starts_with("160."));
        assert_eq!(index.update(current), None);

        builds(&mut index, "linuxarm64").retain(|build| !build.cef_version.starts_with("160."));
        assert_eq!(index.extended_branch(current), None);
    }

    #[test]
    fn branches_between_two_extended_ones_are_skipped() {
        let index = recorded();
        let release = index.extended_branch(number("152.0.15")).unwrap();
        assert_eq!(release.version, NEWEST);
        assert_eq!(index.extended_branch(number("156.0.0")), None);
    }
}
