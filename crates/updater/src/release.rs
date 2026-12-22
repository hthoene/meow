//! Description of a release, as it is published and as it lies next to an installed version.

use std::{collections::HashSet, env::consts};

use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::{digest::Digest, error::Error};

/// Installed versions read the releases of all later ones, so fields are only ever added. A change
/// that old versions must not install raises this number.
const FORMAT: u32 = 1;

/// Everything that belongs to one version for one system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    format: u32,
    /// Only the signed description belongs to a channel. To offer the same files in another one, sign
    /// it again with that name.
    pub channel: String,
    pub target: String,
    pub version: Version,
    /// Where the archive with all downloads of this version is published, relative to the address for
    /// updates.
    pub archive: String,
    pub files: Vec<ReleaseFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFile {
    /// Relative to the folder of the version, separated by `/`.
    pub path: String,
    pub size_bytes: u64,
    pub sha256: Digest,
    #[serde(default)]
    pub executable: bool,
    /// The whole file, compressed with Zstandard.
    pub download: Download,
    /// Smaller downloads for those who have an earlier version of the file.
    #[serde(default)]
    pub patches: Vec<Patch>,
}

/// Part of the archive. One file per version is easy to publish anywhere, and everyone still loads only
/// the parts they need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Download {
    pub offset_bytes: u64,
    pub size_bytes: u64,
    pub sha256: Digest,
}

/// Turns the file with the checksum `from` into the new one: `bidiff`, compressed with Zstandard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    pub from: Digest,
    pub download: Download,
}

impl Release {
    pub fn new(
        channel: &str,
        target: &str,
        version: Version,
        archive: &str,
        files: Vec<ReleaseFile>,
    ) -> Self {
        Self {
            format: FORMAT,
            channel: channel.to_owned(),
            target: target.to_owned(),
            version,
            archive: archive.to_owned(),
            files,
        }
    }

    /// Where the newest release of a channel is published, relative to the address for updates.
    pub fn published_path(channel: &str, target: &str) -> String {
        format!("{channel}/{target}.json")
    }

    /// System and processor that this Meow is built for, for example `windows-x86_64`.
    pub fn current_target() -> String {
        format!("{}-{}", consts::OS, consts::ARCH)
    }

    pub(crate) fn check(self) -> Result<Self, Error> {
        if self.format != FORMAT {
            return Err(Error::InvalidRelease("it needs a newer version of Meow"));
        }
        if !is_safe(&self.archive) {
            return Err(Error::InvalidRelease("the archive has a forbidden path"));
        }
        let mut paths = HashSet::new();
        for file in &self.files {
            if !is_safe(&file.path) || !paths.insert(file.path.to_ascii_lowercase()) {
                return Err(Error::InvalidRelease("a file has a forbidden path"));
            }
        }
        Ok(self)
    }
}

/// Whether a path stays inside the folder of its version on every system.
fn is_safe(path: &str) -> bool {
    path.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part.ends_with('.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-+@".contains(&byte))
    })
}

/// A [`Release`] exactly as it was signed. Text and signature travel in one file, so they always
/// belong together.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedRelease {
    pub release: String,
    /// In the format of minisign.
    pub signature: String,
}

impl SignedRelease {
    /// Returns the description if one of the keys has signed it.
    pub fn verify(&self, keys: &TrustedKeys) -> Result<Release, Error> {
        let signature =
            Signature::decode(&self.signature).map_err(|_error| Error::UntrustedRelease)?;
        let trusted = keys.0.iter().any(|key| {
            let allow_legacy = false;
            key.verify(self.release.as_bytes(), &signature, allow_legacy)
                .is_ok()
        });
        if trusted {
            serde_json::from_str::<Release>(&self.release)?.check()
        } else {
            Err(Error::UntrustedRelease)
        }
    }
}

/// Public keys whose releases are installed. Several allow a key to be replaced: releases are signed
/// with the old one until every installation knows the new one.
#[derive(Debug, Clone)]
pub struct TrustedKeys(Vec<PublicKey>);

impl TrustedKeys {
    /// Reads minisign keys that are separated by spaces.
    pub fn parse(keys: &str) -> Result<Self, Error> {
        let keys: Result<Vec<_>, _> = keys
            .split_whitespace()
            .map(PublicKey::from_base64)
            .collect();
        match keys {
            Ok(keys) if !keys.is_empty() => Ok(Self(keys)),
            _ => Err(Error::InvalidKey),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_never_leave_the_folder_of_the_version() {
        assert!(is_safe("locales/en-US.pak"));
        for path in [
            "",
            "/etc/passwd",
            "../meow.exe",
            "a/../../b",
            "C:/x",
            "a\\..\\b",
            "a//b",
            "a/",
            "file:stream",
            "trailing.",
        ] {
            assert!(!is_safe(path), "{path}");
        }
    }

    #[test]
    fn refuses_a_release_that_needs_a_newer_meow() {
        let mut release = Release::new(
            "stable",
            "linux-x86_64",
            Version::new(1, 0, 0),
            "v1/archive",
            Vec::new(),
        );
        assert!(release.clone().check().is_ok());
        release.format += 1;
        assert!(matches!(release.check(), Err(Error::InvalidRelease(_))));
    }
}
