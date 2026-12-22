use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use crate::{
    digest::Digest,
    error::{Error, IoContext},
    files,
    release::Download,
    transport::Transport,
};

const CHUNK_BYTES: usize = 64 * 1024;

/// Loads parts of an archive into a folder, slowly enough to leave room for browsing.
pub(crate) struct Downloader<'a> {
    pub(crate) transport: &'a dyn Transport,
    pub(crate) archive: &'a str,
    pub(crate) folder: PathBuf,
    pub(crate) max_bytes_per_second: Option<u64>,
    /// Asked after every chunk.
    pub(crate) is_interrupted: &'a dyn Fn() -> bool,
}

impl Downloader<'_> {
    /// Returns a file with exactly the promised content. An interrupted download continues where it
    /// stopped, even after a restart.
    pub(crate) fn fetch(&self, download: &Download) -> Result<PathBuf, Error> {
        let name = local_name(download);
        let path = self.folder.join(&name);
        let mut present = files::size_bytes(&path).unwrap_or(0);
        if present > download.size_bytes {
            files::remove_if_exists(&path)?;
            present = 0;
        }
        if present < download.size_bytes {
            self.load(download, present, &path)?;
        }
        if Digest::of_file(&path)? == download.sha256 {
            return Ok(path);
        }
        files::remove_if_exists(&path)?;
        Err(Error::Damaged(name))
    }

    fn load(&self, download: &Download, present: u64, path: &Path) -> Result<(), Error> {
        let start = download.offset_bytes.saturating_add(present);
        let end = download.offset_bytes.saturating_add(download.size_bytes);
        let mut body = self.transport.get(self.archive, Some(start..end))?;
        // A server that only sends whole files starts too early.
        let early = start.saturating_sub(body.offset_bytes);
        io::copy(&mut (&mut body.content).take(early), &mut io::sink())
            .map_err(Error::Connection)?;
        let missing = end.saturating_sub(start);
        let mut content = body.content.take(missing);
        let mut file = File::options()
            .create(true)
            .append(true)
            .open(path)
            .at(path)?;
        let mut chunk = vec![0; CHUNK_BYTES];
        let started = Instant::now();
        let mut loaded = 0;
        loop {
            let length = content.read(&mut chunk).map_err(Error::Connection)?;
            if length == 0 {
                break;
            }
            file.write_all(chunk.get(..length).unwrap_or_default())
                .at(path)?;
            loaded += length as u64;
            if (self.is_interrupted)() {
                return Err(Error::Interrupted);
            }
            self.slow_down(loaded, started);
        }
        if loaded < missing {
            return Err(Error::Connection(io::ErrorKind::UnexpectedEof.into()));
        }
        Ok(())
    }

    fn slow_down(&self, loaded: u64, started: Instant) {
        if let Some(limit) = self.max_bytes_per_second {
            let planned = Duration::from_millis(loaded.saturating_mul(1000) / limit.max(1));
            thread::sleep(planned.saturating_sub(started.elapsed()));
        }
    }

    /// Creates the folder and deletes what earlier releases left there.
    pub(crate) fn prepare(&self, wanted: &[String]) -> Result<(), Error> {
        fs::create_dir_all(&self.folder).at(&self.folder)?;
        for entry in fs::read_dir(&self.folder).at(&self.folder)? {
            let entry = entry.at(&self.folder)?;
            if !wanted.iter().any(|name| entry.file_name() == name.as_str()) {
                files::remove_if_exists(&entry.path())?;
            }
        }
        Ok(())
    }
}

/// Named after the content, so that a later release can go on with it.
pub(crate) fn local_name(download: &Download) -> String {
    format!("{}.zst", download.sha256)
}
