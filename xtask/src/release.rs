//! Turns a version into the files that updates are loaded from: an archive with every file and with
//! patches for an older version, and an unsigned description of it.

use std::{
    fs::{self, File},
    io::{self, Seek, Write},
    path::Path,
};

use meow_updater::{Digest, Download, Installation, InstalledFiles, Patch, Release, ReleaseFile};

use crate::{cef::Target, error::Error, files, package};

const LEVEL: i32 = 19;
/// Everyone who updates needs this much memory.
const WINDOW_BYTES_LOG2: u32 = 24;
const THREADS: u32 = 4;
/// A patch for a small file saves nothing noticeable.
const MIN_PATCHED_BYTES: u64 = 256 * 1024;
/// The list of files describes a version and is not part of it.
const LIST: &str = "files.json";

pub(crate) fn create(root: &Path, target: &Target, older: Option<&Path>) -> Result<(), Error> {
    let version = package::version()?;
    let folder = Installation::at(&package::installed(root, target)).version_folder(&version);
    let target = target.name();
    let output = root.join("target/release-files");
    files::remove_folder(&output)?;
    files::create_folder(&output)?;

    let name = format!("meow-{version}-{target}.bin");
    let path = output.join(&name);
    let mut archive = Archive {
        file: File::create(&path).map_err(Error::file(&path))?,
        path: &path,
    };
    let older = Older::read(older)?;
    let mut described = Vec::new();
    for (file, digest) in package::checksums(&folder)? {
        if file != LIST {
            described.push(archive.add(&folder, file, digest, &older)?);
        }
    }
    // The channel is chosen when the description is signed.
    let release = Release::new(
        "unsigned",
        &target,
        version.clone(),
        &format!("v{version}/{name}"),
        described,
    );
    let description = output.join(format!("{target}.json"));
    let text = serde_json::to_string(&release).map_err(|source| Error::Json {
        origin: "the release".to_owned(),
        source,
    })?;
    files::write(&description, &text)?;
    println!("{}", output.display());
    Ok(())
}

/// The version that patches start from.
struct Older<'a> {
    folder: &'a Path,
    files: InstalledFiles,
}

impl<'a> Older<'a> {
    fn read(folder: Option<&'a Path>) -> Result<Self, Error> {
        Ok(Self {
            folder: folder.unwrap_or(Path::new("")),
            files: folder.map_or_else(|| Ok(InstalledFiles::new()), package::checksums)?,
        })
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
        older: &Older<'_>,
    ) -> Result<ReleaseFile, Error> {
        let content = read(&folder.join(&file))?;
        let size_bytes = content.len() as u64;
        let mut patches = Vec::new();
        if let Some(from) = older.files.get(&file)
            && *from != digest
            && size_bytes >= MIN_PATCHED_BYTES
        {
            let old = read(&older.folder.join(&file))?;
            let download = self.append(|output| {
                bidiff::simple_diff(&old, &content, output).map_err(io::Error::other)
            })?;
            patches.push(Patch {
                from: *from,
                download,
            });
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
