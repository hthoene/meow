use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fs,
    io::{self, Cursor, Read},
    ops::Range,
    path::Path,
};

use meow_updater::{
    Body, Digest, Download, Error, Installation, InstalledFiles, Patch, Release, ReleaseFile,
    SignedRelease, Transport, TrustedKeys, Version,
};
use minisign::{KeyAlgorithm, KeyPair};
use ruzstd::encoding::{CompressionLevel, compress_to_vec};

pub(crate) const CHANNEL: &str = "stable";
pub(crate) type Files<'a> = &'a [(&'a str, &'a [u8])];

/// A server for releases that can be made to misbehave.
pub(crate) struct Publisher {
    keys: KeyPair,
    published: RefCell<HashMap<String, Vec<u8>>>,
    /// Requested parts of archives.
    pub(crate) requests: RefCell<Vec<Range<u64>>>,
    /// Cuts every connection after this many bytes.
    pub(crate) cut_after: Cell<Option<usize>>,
    pub(crate) supports_ranges: Cell<bool>,
}

impl Publisher {
    pub(crate) fn new() -> Self {
        Self {
            keys: KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap(),
            published: RefCell::default(),
            requests: RefCell::default(),
            cut_after: Cell::new(None),
            supports_ranges: Cell::new(true),
        }
    }

    pub(crate) fn trusted_keys(&self) -> TrustedKeys {
        TrustedKeys::parse(&self.keys.pk.to_base64()).unwrap()
    }

    /// Publishes a version, with patches for the files of `previous`.
    pub(crate) fn publish(&self, version: &Version, files: Files, previous: Files) -> Release {
        let mut archive = Vec::new();
        let files = files
            .iter()
            .map(|(path, content)| {
                let old = previous.iter().find(|(old_path, _)| old_path == path);
                let patches = old.map(|(_, old)| {
                    let mut patch = Vec::new();
                    bidiff::simple_diff(old, content, &mut patch).unwrap();
                    Patch {
                        from: Digest::of(old),
                        download: append(&mut archive, &patch),
                    }
                });
                describe(path, content, append(&mut archive, content), patches)
            })
            .collect();
        let path = format!("v{version}/archive");
        self.published.borrow_mut().insert(path.clone(), archive);
        let target = Release::current_target();
        let release = Release::new(CHANNEL, &target, version.clone(), &path, files);
        self.publish_release(CHANNEL, &release);
        release
    }

    pub(crate) fn publish_release(&self, channel: &str, release: &Release) {
        let path = Release::published_path(channel, &Release::current_target());
        let signed = serde_json::to_vec(&self.sign(release)).unwrap();
        self.published.borrow_mut().insert(path, signed);
    }

    fn sign(&self, release: &Release) -> SignedRelease {
        let release = serde_json::to_string(release).unwrap();
        let content = Cursor::new(release.as_bytes());
        let signature = minisign::sign(Some(&self.keys.pk), &self.keys.sk, content, None, None);
        SignedRelease {
            signature: signature.unwrap().into_string(),
            release,
        }
    }

    /// Changes the published files whose path ends like this.
    pub(crate) fn tamper(&self, end: &str, change: impl Fn(&mut Vec<u8>)) {
        let mut published = self.published.borrow_mut();
        let found = published.iter_mut().filter(|(path, _)| path.ends_with(end));
        found.for_each(|(_, content)| change(content));
    }
}

/// Creates an installation that runs this version, as the installer does.
pub(crate) fn install(root: &Path, version: &Version, files: Files) -> Installation {
    let installation = Installation::at(root);
    place(&installation, version, files);
    installation.activate(version).unwrap();
    installation
}

/// Puts a complete version next to the others.
pub(crate) fn place(installation: &Installation, version: &Version, files: Files) {
    let folder = installation.version_folder(version);
    let mut installed = InstalledFiles::new();
    for (path, content) in files {
        let target = folder.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, content).unwrap();
        installed.insert((*path).to_owned(), Digest::of(content));
    }
    fs::create_dir_all(&folder).unwrap();
    installation.complete(version, &installed).unwrap();
}

fn append(archive: &mut Vec<u8>, content: &[u8]) -> Download {
    let compressed = compress_to_vec(content, CompressionLevel::Fastest);
    let download = Download {
        offset_bytes: archive.len() as u64,
        size_bytes: compressed.len() as u64,
        sha256: Digest::of(&compressed),
    };
    archive.extend(compressed);
    download
}

fn describe(
    path: &str,
    content: &[u8],
    download: Download,
    patches: impl IntoIterator<Item = Patch>,
) -> ReleaseFile {
    ReleaseFile {
        path: path.to_owned(),
        size_bytes: content.len() as u64,
        sha256: Digest::of(content),
        executable: false,
        download,
        patches: patches.into_iter().collect(),
    }
}

impl Transport for &Publisher {
    fn get(&self, path: &str, bytes: Option<Range<u64>>) -> Result<Body, Error> {
        let published = self.published.borrow();
        let content = published.get(path).ok_or(Error::Status(404))?;
        let Some(bytes) = bytes else {
            return Ok(body(0, Cursor::new(content.clone())));
        };
        self.requests.borrow_mut().push(bytes.clone());
        let bytes = if self.supports_ranges.get() {
            bytes
        } else {
            0..content.len() as u64
        };
        let position = |offset: u64| usize::try_from(offset).unwrap();
        let part = content[position(bytes.start)..position(bytes.end)].to_vec();
        Ok(match self.cut_after.get() {
            Some(length) if length < part.len() => body(
                bytes.start,
                Cursor::new(part).take(length as u64).chain(Cut),
            ),
            _ => body(bytes.start, Cursor::new(part)),
        })
    }
}

fn body(offset_bytes: u64, content: impl Read + 'static) -> Body {
    Body {
        offset_bytes,
        content: Box::new(content),
    }
}

/// A connection that breaks.
struct Cut;

impl Read for Cut {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(io::ErrorKind::ConnectionReset.into())
    }
}
