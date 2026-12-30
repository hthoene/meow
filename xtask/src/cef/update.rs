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
    #[error(
        "{CONFIG} has no checksum for {platform}, because {version} was not published for it yet. \
         `cargo xtask cef update` adds it once it is there"
    )]
    NotPublished {
        version: String,
        platform: &'static str,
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
    if news.is_empty() {
        Ok(())
    } else {
        Err(CefError::Outdated.into())
    }
}

/// Writes the newest own build of the branch into `cef.toml`. Without a newer one it adds the platforms
/// that the current one lacked until now.
pub(crate) fn update(root: &Path) -> Result<(), Error> {
    let path = root.join(CONFIG);
    let config = files::read(&path)?;
    let index = load(root, index::ADDRESS)?;
    let releases = load(root, releases::ADDRESS)?;
    let news = News::find(&config, &index, &releases)?;
    news.print();
    let new = if let Some(release) = &news.update {
        take_over(&config, release)?
    } else if !news.late.is_empty() {
        add(&config, &news.late)?
    } else if let Some(release) = news.unfinished {
        return Err(CefError::Incomplete {
            version: release.version.to_owned(),
            missing: release.missing,
        }
        .into());
    } else {
        return Ok(());
    };
    files::write(&path, &new)?;
    println!("updated {CONFIG}");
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
    /// A newer own build that still lacks a platform that Meow is released for.
    unfinished: Option<Release<'a>>,
    /// The checksums of the current build that `cef.toml` does not have yet.
    late: Vec<(&'static str, &'a str)>,
    extended_branch: Option<&'a str>,
}

impl<'a> News<'a> {
    fn find(config: &'a str, index: &'a Index, releases: &'a Releases) -> Result<Self, Error> {
        let current = setting(config, "version")?;
        let number = Number::parse(current).ok_or_else(|| CefError::Version(current.to_owned()))?;
        let published = releases.find(current);
        let mut late = published.map_or_else(Vec::new, |release| release.checksums);
        late.retain(|(platform, _)| setting(config, platform).is_ok_and(str::is_empty));
        Ok(Self {
            current,
            late,
            unfinished: releases.unfinished(number),
            official: index.update(number),
            update: releases.update(number),
            extended_branch: index.extended_branch(number),
        })
    }

    fn is_empty(&self) -> bool {
        self.official.is_none()
            && self.update.is_none()
            && self.unfinished.is_none()
            && self.late.is_empty()
            && self.extended_branch.is_none()
    }

    fn print(&self) {
        println!("current          {}", self.current);
        match self.official {
            Some(version) => println!("official build   {version}"),
            None => println!("no newer official build of this branch"),
        }
        for release in self.update.iter().chain(&self.unfinished) {
            print!("own build        {}", release.version);
            if release.missing.is_empty() {
                println!();
            } else {
                println!(", not there yet for {}", release.missing.join(", "));
            }
        }
        if self.update.is_none() && self.unfinished.is_none() {
            println!("no newer own build of this branch");
        }
        if !self.late.is_empty() {
            let platforms: Vec<_> = self.late.iter().map(|(platform, _)| *platform).collect();
            println!("now there for    {}", platforms.join(", "));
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

/// The content of `cef.toml` with another build. Comments and all other settings stay. Platforms that it
/// lacks lose their checksum, which belongs to the old build.
fn take_over(config: &str, release: &Release<'_>) -> Result<String, Error> {
    let mut config = replace(config, "version", release.version)?;
    for platform in &release.missing {
        config = replace(&config, platform, "")?;
    }
    add(&config, &release.checksums)
}

fn add(config: &str, checksums: &[(&str, &str)]) -> Result<String, Error> {
    let mut config = config.to_owned();
    for (platform, checksum) in checksums {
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
        super::{
            index::tests::recorded as recorded_index,
            releases::tests::{recorded, remove},
        },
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
    fn late_platforms_are_added_without_changing_the_others() {
        let (index, complete) = (recorded_index(), recorded());
        let mut releases = recorded();
        remove(&mut releases, "macosarm64");
        let release = News::find(OLD, &index, &releases).unwrap().update.unwrap();
        let config = take_over(OLD, &release).unwrap();
        assert_eq!(setting(&config, "macosarm64").unwrap(), "");
        assert!(News::find(&config, &index, &releases).unwrap().is_empty());

        let config = replace(&config, "linux64", "known").unwrap();
        let news = News::find(&config, &index, &complete).unwrap();
        assert!(news.update.is_none() && !news.is_empty());
        let platforms: Vec<_> = news.late.iter().map(|(platform, _)| *platform).collect();
        assert_eq!(platforms, ["macosarm64"]);
        let new = add(&config, &news.late).unwrap();
        assert_eq!(setting(&new, "macosarm64").unwrap().len(), 64);
        assert_eq!(setting(&new, "linux64").unwrap(), "known");
        assert!(News::find(&new, &index, &complete).unwrap().is_empty());
    }
}
