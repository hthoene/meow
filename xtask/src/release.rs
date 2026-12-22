//! Turns a version into the files that updates are loaded from: an archive with every file and with
//! patches for older versions, and a signed description of it.

use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{self, Cursor, Seek, Write},
    path::{Path, PathBuf},
};

use meow_updater::{
    Digest, Download, Installation, Patch, Release, ReleaseFile, SignedRelease, TrustedKeys,
};
use minisign::{PublicKey, SecretKeyBox};
use serde::{Serialize, de::DeserializeOwned};

use crate::{cef::Target, error::Error, files, package, update_keys};

const LEVEL: i32 = 19;
/// Everyone who updates needs this much memory.
const WINDOW_BYTES_LOG2: u32 = 24;
const THREADS: u32 = 4;
/// A patch for a small file saves nothing noticeable.
const MIN_PATCHED_BYTES: u64 = 256 * 1024;
/// The list of files describes a version and is not part of it.
const LIST: &str = "files.json";

/// `older` are folders with what this has created for versions that people still have.
pub(crate) fn create(
    root: &Path,
    target: &Target,
    channel: &str,
    older: &[&str],
) -> Result<(), Error> {
    let version = package::version()?;
    let folder = Installation::at(&package::installed(root, target)).version_folder(&version);
    let target = target.name();
    let output = root.join("target/release-files");
    files::remove_folder(&output)?;
    files::create_folder(&output)?;

    let older: Vec<_> = older
        .iter()
        .map(|folder| Older::read(Path::new(folder), &target))
        .collect::<Result<_, _>>()?;
    let name = format!("meow-{version}-{target}.bin");
    let path = output.join(&name);
    let mut archive = Archive {
        file: File::create(&path).map_err(Error::file(&path))?,
        path: &path,
    };
    let mut described = Vec::new();
    for (file, digest) in package::checksums(&folder)? {
        if file != LIST {
            described.push(archive.add(&folder, file, digest, &older)?);
        }
    }
    let archive = format!("v{version}/{name}");
    let release = Release::new(channel, &target, version, &archive, described);
    let signed = sign(root, &release)?;
    files::write(&output.join(format!("{target}.json")), to_json(&signed)?)?;
    println!("{}", output.display());
    Ok(())
}

/// Also makes sure that the versions built from this source accept the signature.
pub(crate) fn sign(root: &Path, release: &Release) -> Result<SignedRelease, Error> {
    let secret = env::var("MEOW_UPDATE_SECRET_KEY").unwrap_or_default();
    // The first line of a key file is a comment. Both ways to copy the key are fine.
    let secret = secret.lines().last().ok_or(Error::NoUpdateKey)?;
    let secret = SecretKeyBox::from_string(&format!("untrusted comment: key\n{secret}\n"))?
        .into_unencrypted_secret_key()?;
    let public = PublicKey::from_secret_key(&secret)?;
    let release = to_json(release)?;
    let content = Cursor::new(&release);
    let signature = minisign::sign(Some(&public), &secret, content, None, None)?.into_string();
    let signed = SignedRelease { release, signature };
    let trusted = update_keys::load(root)?.unwrap_or_default();
    signed.verify(&TrustedKeys::parse(&trusted)?)?;
    Ok(signed)
}

pub(crate) fn to_json(value: &impl Serialize) -> Result<String, Error> {
    serde_json::to_string(value).map_err(invalid_json("the release"))
}

pub(crate) fn from_json<T: DeserializeOwned>(path: &Path, text: &str) -> Result<T, Error> {
    serde_json::from_str(text).map_err(invalid_json(&path.to_string_lossy()))
}

fn invalid_json(origin: &str) -> impl FnOnce(serde_json::Error) -> Error {
    move |source| Error::Json {
        origin: origin.to_owned(),
        source,
    }
}

/// A published version that patches start from.
struct Older {
    path: PathBuf,
    archive: Vec<u8>,
    files: HashMap<String, ReleaseFile>,
}

impl Older {
    fn read(folder: &Path, target: &str) -> Result<Self, Error> {
        let description = folder.join(format!("{target}.json"));
        let signed: SignedRelease = from_json(&description, &files::read(&description)?)?;
        let release: Release = from_json(&description, &signed.release)?;
        let name = release.archive.rsplit('/').next().unwrap_or_default();
        let path = folder.join(name);
        Ok(Self {
            archive: read(&path)?,
            path,
            files: release
                .files
                .into_iter()
                .map(|file| (file.path.clone(), file))
                .collect(),
        })
    }

    fn content(&self, file: &ReleaseFile) -> Result<Vec<u8>, Error> {
        let Download {
            offset_bytes,
            size_bytes,
            ..
        } = file.download;
        let start = usize::try_from(offset_bytes).ok();
        let size = usize::try_from(size_bytes).ok();
        let part = start
            .zip(size)
            .and_then(|(start, size)| self.archive.get(start..)?.get(..size))
            .ok_or_else(|| Error::Archive(self.path.clone()))?;
        zstd::decode_all(part).map_err(Error::file(&self.path))
    }
}

struct Archive<'a> {
    file: File,
    path: &'a Path,
}

impl Archive<'_> {
    fn add(
        &mut self,
        folder: &Path,
        file: String,
        digest: Digest,
        older: &[Older],
    ) -> Result<ReleaseFile, Error> {
        let content = read(&folder.join(&file))?;
        let size_bytes = content.len() as u64;
        let mut patches = Vec::new();
        for older in older {
            let Some(old) = older.files.get(&file) else {
                continue;
            };
            let from = old.sha256;
            let is_known = from == digest || patches.iter().any(|patch: &Patch| patch.from == from);
            if is_known || size_bytes < MIN_PATCHED_BYTES {
                continue;
            }
            let old = older.content(old)?;
            let download = self.append(|output| {
                bidiff::simple_diff(&old, &content, output).map_err(io::Error::other)
            })?;
            patches.push(Patch { from, download });
        }
        let program = Path::new(&file).extension();
        Ok(ReleaseFile {
            size_bytes,
            sha256: digest,
            executable: program.is_some_and(|kind| kind == "exe"),
            download: self.append(|output| output.write_all(&content))?,
            patches,
            path: file,
        })
    }

    fn append(
        &mut self,
        write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
    ) -> Result<Download, Error> {
        let compressed = compress(write).map_err(Error::file(self.path))?;
        let offset_bytes = self
            .file
            .stream_position()
            .map_err(Error::file(self.path))?;
        self.file
            .write_all(&compressed)
            .map_err(Error::file(self.path))?;
        Ok(Download {
            offset_bytes,
            size_bytes: compressed.len() as u64,
            sha256: Digest::of(&compressed),
        })
    }
}

fn compress(write: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<Vec<u8>> {
    let mut encoder = zstd::Encoder::new(Vec::new(), LEVEL)?;
    encoder.window_log(WINDOW_BYTES_LOG2)?;
    encoder.multithread(THREADS)?;
    write(&mut encoder)?;
    encoder.finish()
}

fn read(path: &Path) -> Result<Vec<u8>, Error> {
    fs::read(path).map_err(Error::file(path))
}
