//! Meow's own builds. They are the official ones with the decoders for H.264 and AAC, which those leave
//! out.

use serde::Deserialize;

use super::{TARGETS, index::Number};

/// A build takes about a day, so the newest ones are always among these.
pub(super) const ADDRESS: &str =
    "https://api.github.com/repos/hthoene/meow-cef/releases?per_page=30";
pub(super) const DOWNLOADS: &str = "https://github.com/hthoene/meow-cef/releases/download";

/// In front of the checksums that GitHub calculates.
const ALGORITHM: &str = "sha256:";

#[derive(Debug, Deserialize)]
#[serde(transparent)]
pub(super) struct Releases(Vec<Published>);

#[derive(Debug, Deserialize)]
struct Published {
    tag_name: String,
    assets: Vec<File>,
}

#[derive(Debug, Deserialize)]
struct File {
    name: String,
    /// Missing until the file is there completely.
    digest: Option<String>,
}

/// A build and what there is of it. Each platform is published as soon as it is done.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Release<'a> {
    pub(super) version: &'a str,
    /// The name of each platform with the checksum of its archive.
    pub(super) checksums: Vec<(&'static str, &'a str)>,
    /// The platforms whose archive is not there yet.
    pub(super) missing: Vec<&'static str>,
}

impl Releases {
    /// The newest build of the same branch, if it is newer than the current one.
    pub(super) fn update(&self, current: Number) -> Option<Release<'_>> {
        let (_, published) = self
            .0
            .iter()
            .filter_map(|published| Some((Number::parse(&published.tag_name)?, published)))
            .filter(|(number, _)| number.branch() == current.branch() && *number > current)
            .max_by_key(|(number, _)| *number)?;
        let mut release = Release {
            version: &published.tag_name,
            checksums: Vec::new(),
            missing: Vec::new(),
        };
        for target in &TARGETS {
            match published.checksum(&target.archive_name(&published.tag_name)) {
                Some(checksum) => release.checksums.push((target.download, checksum)),
                None => release.missing.push(target.download),
            }
        }
        Some(release)
    }
}

impl Published {
    fn checksum(&self, archive: &str) -> Option<&str> {
        let file = self.assets.iter().find(|file| file.name == archive)?;
        file.digest.as_deref()?.strip_prefix(ALGORITHM)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::json;

    use super::*;

    pub(in crate::cef) const NEWEST: &str = "156.0.35+gee5e2fa+chromium-156.0.8078.149+meow.2";

    /// The answer of GitHub, reduced to what is read.
    pub(in crate::cef) fn recorded() -> Releases {
        let release = |version: &str| {
            let assets: Vec<_> = TARGETS
                .iter()
                .flat_map(|target| {
                    let name = target.archive_name(version);
                    let digest = format!("sha256:{}", "0a".repeat(32));
                    [
                        json!({ "name": format!("{name}.sha256"), "digest": "sha256:b" }),
                        json!({ "name": name, "digest": digest }),
                    ]
                })
                .collect();
            json!({ "tag_name": version, "assets": assets })
        };
        serde_json::from_value(json!([
            release("160.0.5+g1+chromium-160.0.1.1+meow.1"),
            release("156.0.35+gee5e2fa+chromium-156.0.8078.149+meow.1"),
            release(NEWEST),
            release("156.0.34+g69a489b+chromium-156.0.8078.129+meow.3"),
        ]))
        .unwrap()
    }

    fn update<'a>(releases: &'a Releases, current: &str) -> Option<Release<'a>> {
        releases.update(Number::parse(current).unwrap())
    }

    #[test]
    fn the_newest_build_of_the_branch_is_offered() {
        let releases = recorded();
        let release = update(&releases, "156.0.34").unwrap();
        assert_eq!(release.version, NEWEST);
        assert_eq!(release.missing, [""; 0]);
        let platforms: Vec<_> = release.checksums.iter().map(|(name, _)| *name).collect();
        assert_eq!(platforms, TARGETS.map(|target| target.download));
        assert!(release.checksums.iter().all(|(_, sum)| sum.len() == 64));
        assert_eq!(update(&releases, NEWEST), None);
    }

    #[test]
    fn a_platform_without_a_complete_archive_is_missing() {
        let mut releases = recorded();
        for file in &mut releases.0[2].assets {
            if file.name.contains("windows64") {
                file.digest = None;
            }
        }
        releases.0[2]
            .assets
            .retain(|file| !file.name.contains("macosarm64"));
        let release = update(&releases, "156.0.34").unwrap();
        assert_eq!(release.missing, ["windows64", "macosarm64"]);
    }
}
