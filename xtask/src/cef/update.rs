//! Takes over newer builds of CEF. Security fixes come with them, so Meow follows every build of its
//! branch. A new branch changes the API and is only reported.

use std::path::Path;

use serde::de::DeserializeOwned;

use super::{
    CONFIG,
    index::{self, Index, Number},
    releases::{self, Release, Releases},
    setting,
};
use crate::{error::Error, files};

#[derive(Debug, thiserror::Error)]
pub(crate) enum CefError {
    #[error("{CONFIG} is outdated")]
    Outdated,
    #[error("nothing was changed, because {version} is not there yet for {}", .missing.join(", "))]
    Incomplete {
        version: String,
        missing: Vec<&'static str>,
    },
    #[error("cannot read the version {0} in {CONFIG}")]
    Version(String),
}

/// Lists what is newer than the build in `cef.toml` and fails if there is anything.
pub(crate) fn check(root: &Path) -> Result<(), Error> {
    let config = files::read(&root.join(CONFIG))?;
    let index = load(root, index::ADDRESS)?;
    let releases = load(root, releases::ADDRESS)?;
    let news = News::find(&config, &index, &releases)?;
    news.print();
    if news.official.is_none() && news.update.is_none() && news.extended_branch.is_none() {
        Ok(())
    } else {
        Err(CefError::Outdated.into())
    }
}

/// Writes the newest own build of the branch into `cef.toml`. Without a newer one it writes nothing.
pub(crate) fn update(root: &Path) -> Result<(), Error> {
    let path = root.join(CONFIG);
    let config = files::read(&path)?;
    let index = load(root, index::ADDRESS)?;
    let releases = load(root, releases::ADDRESS)?;
    let news = News::find(&config, &index, &releases)?;
    news.print();
    if let Some(release) = &news.update {
        files::write(&path, &take_over(&config, release)?)?;
        println!("updated {CONFIG}");
    }
    Ok(())
}

fn load<T: DeserializeOwned>(root: &Path, address: &str) -> Result<T, Error> {
    let text = super::download(root, &[address])?;
    serde_json::from_str(&text).map_err(|source| Error::Json {
        origin: address.to_owned(),
        source,
    })
}

struct News<'a> {
    current: &'a str,
    /// Only tells that an own build has to follow.
    official: Option<&'a str>,
    update: Option<Release<'a>>,
    extended_branch: Option<&'a str>,
}

impl<'a> News<'a> {
    fn find(config: &'a str, index: &'a Index, releases: &'a Releases) -> Result<Self, Error> {
        let current = setting(config, "version")?;
        let number = Number::parse(current).ok_or_else(|| CefError::Version(current.to_owned()))?;
        Ok(Self {
            current,
            official: index.update(number),
            update: releases.update(number),
            extended_branch: index.extended_branch(number),
        })
    }

    fn print(&self) {
        println!("current          {}", self.current);
        match self.official {
            Some(version) => println!("official build   {version}"),
            None => println!("no newer official build of this branch"),
        }
        match &self.update {
            Some(release) if release.missing.is_empty() => {
                println!("own build        {}", release.version);
            }
            Some(release) => println!(
                "own build        {}, not there yet for {}",
                release.version,
                release.missing.join(", ")
            ),
            None => println!("no newer own build of this branch"),
        }
        if let Some(version) = self.extended_branch {
            println!(
                "extended branch  {version}\n  \
                 needs an own build, the crates cef and cef-dll-sys for this branch, crate_version in \
                 {CONFIG} and possibly changes in crates/engine-cef"
            );
        }
    }
}

/// The content of `cef.toml` with another build. Comments and all other settings stay.
fn take_over(config: &str, release: &Release<'_>) -> Result<String, Error> {
    if !release.missing.is_empty() {
        return Err(CefError::Incomplete {
            version: release.version.to_owned(),
            missing: release.missing.clone(),
        }
        .into());
    }
    let mut config = replace(config, "version", release.version)?;
    for (platform, checksum) in &release.checksums {
        config = replace(&config, platform, checksum)?;
    }
    Ok(config)
}

fn replace(config: &str, name: &str, value: &str) -> Result<String, Error> {
    setting(config, name)?;
    let is_setting = |line: &str| {
        line.split_once('=')
            .is_some_and(|(key, _)| key.trim() == name)
    };
    let lines = config.lines().map(|line| {
        if is_setting(line) {
            format!("{name} = \"{value}\"\n")
        } else {
            format!("{line}\n")
        }
    });
    Ok(lines.collect())
}

#[cfg(test)]
mod tests {
    use super::{
        super::{index::tests::recorded as recorded_index, releases::tests::recorded},
        *,
    };

    const OLD: &str = "\
# The version = \"1\" in a comment stays.
version = \"156.0.30+g6028375+chromium-156.0.8078.96\"
crate_version = \"156.0.30\"

linux64 = \"a\"
linuxarm64 = \"b\"
windows64 = \"c\"
windowsarm64 = \"d\"
macosx64 = \"e\"
macosarm64 = \"f\"
";

    #[test]
    fn only_the_version_and_the_checksums_change() {
        let (index, releases) = (recorded_index(), recorded());
        let release = News::find(OLD, &index, &releases).unwrap().update.unwrap();
        let new = take_over(OLD, &release).unwrap();
        let changed: Vec<_> = OLD
            .lines()
            .zip(new.lines())
            .filter(|(a, b)| a != b)
            .collect();
        assert_eq!(changed.len(), 1 + release.checksums.len());
        assert_eq!(new.lines().count(), OLD.lines().count());
        assert_eq!(setting(&new, "version").unwrap(), release.version);
        for (platform, checksum) in &release.checksums {
            assert_eq!(setting(&new, platform).unwrap(), *checksum);
        }
        assert!(
            News::find(&new, &index, &releases)
                .unwrap()
                .update
                .is_none()
        );
    }

    #[test]
    fn an_incomplete_build_is_not_taken_over() {
        let (index, releases) = (recorded_index(), recorded());
        let mut release = News::find(OLD, &index, &releases).unwrap().update.unwrap();
        release.missing.push("macosarm64");
        let error = take_over(OLD, &release).unwrap_err();
        assert!(error.to_string().contains("macosarm64"));
    }
}
