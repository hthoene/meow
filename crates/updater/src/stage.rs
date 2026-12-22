//! Assembles a new version from what is already here and what has to be downloaded.

use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

use ruzstd::decoding::StreamingDecoder;

use crate::{
    digest::{Digest, HashingWriter},
    download::{Downloader, local_name},
    error::{Error, IoContext},
    files,
    installation::{Installation, InstalledFiles},
    release::{Download, Release, ReleaseFile},
};

/// Copies of files come in chunks of this size.
const BUFFER_BYTES: usize = 256 * 1024;

pub(crate) struct Stage<'a> {
    pub(crate) installation: &'a Installation,
    pub(crate) release: &'a Release,
    pub(crate) downloader: Downloader<'a>,
    /// Folder and content of the version that is running.
    pub(crate) running: (&'a Path, &'a InstalledFiles),
}

impl Stage<'_> {
    /// Puts the complete version in its folder. If this is interrupted, the next call continues.
    pub(crate) fn assemble(&self) -> Result<(), Error> {
        let release = self.release;
        let wanted: Vec<String> = release
            .files
            .iter()
            .flat_map(|file| {
                let patches = file.patches.iter().map(|patch| &patch.download);
                patches.chain([&file.download]).map(local_name)
            })
            .collect();
        self.downloader.prepare(&wanted)?;
        let folder = self.installation.version_folder(&release.version);
        for file in &release.files {
            let target = folder.join(&file.path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).at(parent)?;
            }
            if has_content(&target, file)? || self.reuse(file, &target)? {
                continue;
            }
            self.build(file, &target)?;
        }
        let files = release.files.iter();
        let files = files.map(|file| (file.path.clone(), file.sha256)).collect();
        self.installation.complete(&release.version, &files)?;
        fs::remove_dir_all(&self.downloader.folder).at(&self.downloader.folder)
    }

    /// Takes over a file that did not change. As a link it needs neither time nor space.
    fn reuse(&self, file: &ReleaseFile, target: &Path) -> Result<bool, Error> {
        let Some(source) = self.installed_file(file.sha256) else {
            return Ok(false);
        };
        files::remove_if_exists(target)?;
        let taken = fs::hard_link(&source, target).or_else(|_| fs::copy(&source, target).map(drop));
        if taken.is_ok() && has_content(target, file)? {
            return Ok(true);
        }
        files::remove_if_exists(target)?;
        Ok(false)
    }

    fn build(&self, file: &ReleaseFile, target: &Path) -> Result<(), Error> {
        // A new file, because the old one may be a link to a file of the running version.
        files::remove_if_exists(target)?;
        for patch in &file.patches {
            let Some(old) = self.installed_file(patch.from) else {
                continue;
            };
            match self.apply_patch(&patch.download, &old, file, target) {
                Err(error @ (Error::Damaged(_) | Error::File { .. } | Error::Status(_))) => {
                    tracing::warn!(%error, "a patch does not work, loading the whole file");
                }
                result => return result,
            }
        }
        let source = self.open(&file.download)?;
        write_verified(source, file, target)
    }

    fn apply_patch(
        &self,
        patch: &Download,
        old: &Path,
        file: &ReleaseFile,
        target: &Path,
    ) -> Result<(), Error> {
        let old = File::open(old).at(old)?;
        let source = bipatch::Reader::new(self.open(patch)?, old)
            .map_err(|_error| Error::Damaged(file.path.clone()))?;
        write_verified(source, file, target)
    }

    fn open(&self, download: &Download) -> Result<impl Read, Error> {
        let path = self.downloader.fetch(download)?;
        let compressed = BufReader::new(File::open(&path).at(&path)?);
        let content = StreamingDecoder::new(compressed)
            .map_err(|_error| Error::Damaged(local_name(download)))?;
        Ok(BufReader::with_capacity(BUFFER_BYTES, content))
    }

    fn installed_file(&self, content: Digest) -> Option<PathBuf> {
        let (folder, files) = self.running;
        let (path, _) = files.iter().find(|(_, digest)| **digest == content)?;
        Some(folder.join(path))
    }
}

fn has_content(path: &Path, file: &ReleaseFile) -> Result<bool, Error> {
    Ok(files::size_bytes(path) == Some(file.size_bytes) && Digest::of_file(path)? == file.sha256)
}

/// Writes the file to the disk and keeps it only if it has the promised content.
fn write_verified(source: impl Read, file: &ReleaseFile, target: &Path) -> Result<(), Error> {
    let output = File::create(target).at(target)?;
    let mut writer = HashingWriter::new(BufWriter::with_capacity(BUFFER_BYTES, &output));
    let copied = io::copy(&mut source.take(file.size_bytes + 1), &mut writer);
    writer.flush().at(target)?;
    let digest = writer.digest();
    if copied.is_err() || digest != file.sha256 {
        drop(output);
        files::remove_if_exists(target)?;
        return Err(Error::Damaged(file.path.clone()));
    }
    if file.executable {
        files::make_executable(target)?;
    }
    output.sync_all().at(target)
}
