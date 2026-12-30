//! Loads the build of CEF that `cef.toml` names.
//!
//! The crate `cef-dll-sys` can load CEF itself, but only the build it was released with, and it
//! refuses newer ones. Security fixes must not wait for the crate, so this puts the newer build where
//! the crate looks for its own. The API within a branch of CEF is frozen, so both fit together.

pub(crate) mod imports;
mod index;
mod releases;
mod update;

use std::{
    env, fs, io, iter,
    path::{Path, PathBuf},
    process,
};

use meow_updater::Digest;
use serde_json::json;

pub(crate) use update::{CefError, check, update};

use crate::{error::Error, files, runner};

const CONFIG: &str = "cef.toml";
/// Names the build in the folder, because the file of the crate has to name another one.
const MARKER: &str = "meow-cef-version";

/// An operating system and processor.
pub(crate) struct Target {
    pub(crate) triple: &'static str,
    /// The name in the downloads.
    download: &'static str,
    /// The name the crate gives the folder.
    folder: &'static str,
    /// Meow is released for it, so no build is taken over without it. The others may follow later.
    is_released: bool,
}

const TARGETS: [Target; 6] = [
    Target {
        triple: "x86_64-unknown-linux-gnu",
        download: "linux64",
        folder: "cef_linux_x86_64",
        is_released: true,
    },
    Target {
        triple: "aarch64-unknown-linux-gnu",
        download: "linuxarm64",
        folder: "cef_linux_aarch64",
        is_released: false,
    },
    Target {
        triple: "x86_64-pc-windows-msvc",
        download: "windows64",
        folder: "cef_windows_x86_64",
        is_released: true,
    },
    Target {
        triple: "aarch64-pc-windows-msvc",
        download: "windowsarm64",
        folder: "cef_windows_aarch64",
        is_released: false,
    },
    Target {
        triple: "x86_64-apple-darwin",
        download: "macosx64",
        folder: "cef_macos_x86_64",
        is_released: false,
    },
    Target {
        triple: "aarch64-apple-darwin",
        download: "macosarm64",
        folder: "cef_macos_aarch64",
        is_released: false,
    },
];

impl Target {
    pub(crate) fn find(triple: &str) -> Result<&'static Self, Error> {
        TARGETS
            .iter()
            .find(|target| target.triple == triple)
            .ok_or_else(|| Error::Target(triple.to_owned()))
    }

    pub(crate) fn host() -> Result<&'static Self, Error> {
        let system = match env::consts::OS {
            "windows" => "pc-windows-msvc",
            "macos" => "apple-darwin",
            _ => "unknown-linux-gnu",
        };
        Self::find(&format!("{}-{system}", env::consts::ARCH))
    }

    /// The name in releases, the same as `meow_updater::Release::current_target`.
    pub(crate) fn name(&self) -> String {
        let system = if self.is_windows() {
            "windows"
        } else if self.triple.contains("apple") {
            "macos"
        } else {
            "linux"
        };
        let architecture = self.triple.split('-').next().unwrap_or_default();
        format!("{system}-{architecture}")
    }

    /// The folder in the archive with a build.
    fn folder_name(&self, version: &str) -> String {
        format!("cef_binary_{version}_{}_minimal", self.download)
    }

    fn archive_name(&self, version: &str) -> String {
        format!("{}.tar.xz", self.folder_name(version))
    }

    pub(crate) fn is_windows(&self) -> bool {
        self.triple.contains("windows")
    }
}

/// Makes sure that the build is there and returns its folder.
pub(crate) fn load(root: &Path, target: &Target) -> Result<PathBuf, Error> {
    let config = files::read(&root.join(CONFIG))?;
    let version = setting(&config, "version")?;
    let crate_version = setting(&config, "crate_version")?;
    let store = env::var_os("CEF_PATH").ok_or(Error::CefPath)?;
    let parent = Path::new(&store).join(crate_version);
    let folder = parent.join(target.folder);
    if fs::read_to_string(folder.join(MARKER)).is_ok_and(|found| found == version) {
        return Ok(folder);
    }
    let checksum = setting(&config, target.download)?;
    if checksum.is_empty() {
        return Err(CefError::NotPublished {
            version: version.to_owned(),
            platform: target.download,
        }
        .into());
    }
    let temporary = parent.join(format!("loading-{}", process::id()));
    files::create_folder(&temporary)?;
    let result = install(
        &temporary,
        &folder,
        &Build {
            version,
            crate_version,
            target,
            checksum,
        },
    );
    files::remove_folder(&temporary)?;
    result.map(|()| folder)
}

/// The variable with the folders that the system searches for libraries, and its value with CEF in it.
///
/// Tests of the engine may need CEF to start. The crate only puts it next to them when its build script
/// runs, and caches in CI do not keep that copy.
pub(crate) fn library_path(folder: &Path) -> Result<(&'static str, String), Error> {
    let variable = if cfg!(windows) {
        "PATH"
    } else {
        "LD_LIBRARY_PATH"
    };
    let known = env::var_os(variable);
    let known = known.iter().flat_map(env::split_paths);
    let folders = env::join_paths(iter::once(folder.to_owned()).chain(known))
        .map_err(|cause| Error::file(folder)(io::Error::other(cause)))?;
    Ok((variable, folders.to_string_lossy().into_owned()))
}

struct Build<'a> {
    version: &'a str,
    crate_version: &'a str,
    target: &'a Target,
    checksum: &'a str,
}

fn install(temporary: &Path, folder: &Path, build: &Build<'_>) -> Result<(), Error> {
    let name = build.target.archive_name(build.version);
    let archive = temporary.join("cef.tar.xz");
    let address = format!("{}/{}/{name}", releases::DOWNLOADS, build.version).replace('+', "%2B");
    let archive_name = archive.to_string_lossy();
    download(temporary, &["--output", &archive_name, &address])?;
    let content = fs::read(&archive).map_err(Error::file(&archive))?;
    if Digest::of(&content).to_string() != build.checksum {
        return Err(Error::Checksum(name));
    }
    runner::run(temporary, "tar", &["-xf", "cef.tar.xz"])?;

    let unpacked = temporary.join(build.target.folder_name(build.version));
    let ready = temporary.join("ready");
    arrange(&unpacked, &ready)?;
    // The crate refuses builds that are newer than itself.
    let description = json!({
        "type": "minimal",
        "name": format!("cef_binary_{}", build.crate_version),
        "sha1": build.checksum, // The crate only wants it to be there.
    });
    files::write(&ready.join("archive.json"), description.to_string())?;
    files::write(&ready.join(MARKER), build.version)?;
    if folder.exists() {
        files::rename(folder, &temporary.join("old"))?;
    }
    files::rename(&ready, folder)
}

/// Returns what curl prints.
fn download(folder: &Path, args: &[&str]) -> Result<String, Error> {
    let options = [
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--retry",
        "5",
    ];
    runner::run(folder, "curl", &[&options[..], args].concat())
}

/// Puts the files where the crate expects them.
fn arrange(unpacked: &Path, ready: &Path) -> Result<(), Error> {
    files::rename(&unpacked.join("Release"), ready)?;
    let resources = unpacked.join("Resources");
    if resources.exists() {
        for name in files::names(&resources)? {
            files::rename(&resources.join(&name), &ready.join(&name))?;
        }
    }
    for name in [
        "CMakeLists.txt",
        "CREDITS.html",
        "LICENSE.txt",
        "cmake",
        "include",
        "libcef_dll",
    ] {
        files::rename(&unpacked.join(name), &ready.join(name))?;
    }
    Ok(())
}

/// The value of `name = "value"`. The file has no other syntax, so a parser would be too much.
fn setting<'a>(config: &'a str, name: &str) -> Result<&'a str, Error> {
    config
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim().trim_matches('"'))
        .ok_or_else(|| Error::Setting(name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_released_target_has_a_checksum() {
        let config = include_str!("../../cef.toml");
        for target in &TARGETS {
            let checksum = setting(config, target.download).unwrap();
            let is_missing = checksum.is_empty() && !target.is_released;
            assert!(
                is_missing || checksum.parse::<Digest>().is_ok(),
                "{}",
                target.download
            );
        }
        let names = config.lines().filter_map(|line| line.split_once(" = "));
        let names = names.filter(|(name, _)| !name.starts_with('#'));
        assert_eq!(names.count(), TARGETS.len() + 2);
        assert!(setting(config, "missing").is_err());
    }
}
