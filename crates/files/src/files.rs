//! The files of a profile as Meow itself uses them.

use std::{
    fs::{self, File, Metadata},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    block::visible_size,
    content::{Content, RawFile},
    hidden::HiddenFolder,
    key::ProfileKey,
};

/// A folder of a profile. All paths are relative to it, and only the disk shows whether the files are
/// encrypted.
#[derive(Debug, Clone)]
pub struct Files {
    place: Place,
    /// The part of the path below `place`.
    folder: PathBuf,
}

#[derive(Debug, Clone)]
enum Place {
    Readable(PathBuf),
    Encrypted(Arc<Encryption>),
}

/// Where the files of an open protected profile lie, and their key.
#[derive(Debug)]
pub struct Encryption {
    pub folder: HiddenFolder,
    pub key: ProfileKey,
}

/// What a folder contains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_folder: bool,
}

impl Files {
    pub fn readable(folder: PathBuf) -> Self {
        Self {
            place: Place::Readable(folder),
            folder: PathBuf::new(),
        }
    }

    pub(crate) fn encrypted(encryption: Encryption) -> Self {
        Self {
            place: Place::Encrypted(Arc::new(encryption)),
            folder: PathBuf::new(),
        }
    }

    /// None if everyone can read the files.
    pub fn encryption(&self) -> Option<&Arc<Encryption>> {
        match &self.place {
            Place::Readable(_) => None,
            Place::Encrypted(encryption) => Some(encryption),
        }
    }

    /// A folder below this one, which may not exist yet.
    #[must_use]
    pub fn folder(&self, name: impl AsRef<Path>) -> Self {
        Self {
            place: self.place.clone(),
            folder: self.folder.join(name),
        }
    }

    /// The path on the disk. Other code must not use it for files that have to stay secret.
    pub fn path(&self, path: impl AsRef<Path>) -> io::Result<PathBuf> {
        let path = self.folder.join(path);
        match &self.place {
            Place::Readable(folder) => Ok(folder.join(path)),
            Place::Encrypted(encryption) => encryption.folder.hide(&encryption.key, &path),
        }
    }

    pub fn exists(&self, path: impl AsRef<Path>) -> bool {
        self.path(path).is_ok_and(|path| path.exists())
    }

    pub fn metadata(&self, path: impl AsRef<Path>) -> io::Result<Metadata> {
        fs::metadata(self.path(path)?)
    }

    /// The size of a file. That of its metadata is the one on the disk.
    pub fn size(&self, path: impl AsRef<Path>) -> io::Result<u64> {
        let size = self.metadata(path)?.len();
        Ok(match &self.place {
            Place::Readable(_) => size,
            Place::Encrypted(_) => visible_size(size),
        })
    }

    pub fn read(&self, path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        let file = self.open(path)?;
        let size = usize::try_from(file.size()?).map_err(|_| io::ErrorKind::FileTooLarge)?;
        let mut content = vec![0; size];
        let length = file.read_at(&mut content, 0)?;
        content.truncate(length);
        Ok(content)
    }

    /// Reads at most this many bytes from the middle of a file.
    pub fn read_part(
        &self,
        path: impl AsRef<Path>,
        start: u64,
        length: usize,
    ) -> io::Result<Vec<u8>> {
        let mut content = vec![0; length];
        let length = self.open(path)?.read_at(&mut content, start)?;
        content.truncate(length);
        Ok(content)
    }

    /// Creates or replaces a file.
    pub fn write(&self, path: impl AsRef<Path>, content: &[u8]) -> io::Result<()> {
        self.create(path)?.write_at(content, 0)
    }

    /// Like [`Files::write`], but returns once the content is really on the disk.
    pub fn write_through(&self, path: impl AsRef<Path>, content: &[u8]) -> io::Result<()> {
        let file = self.create(path)?;
        file.write_at(content, 0)?;
        file.disk.0.sync_all()
    }

    /// Writes to the end of a file, which need not exist.
    pub fn append(&self, path: impl AsRef<Path>, content: &[u8]) -> io::Result<()> {
        let mut options = File::options();
        options.read(true).write(true).create(true).truncate(false);
        let file = self.prepare(options.open(self.path(path)?)?, true)?;
        file.write_at(content, file.size()?)
    }

    /// Creates this folder and all above it.
    pub fn create_folder(&self, path: impl AsRef<Path>) -> io::Result<()> {
        fs::create_dir_all(self.path(path)?)
    }

    pub fn rename(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
        self.move_to(from, self, to)
    }

    /// Copies a file to another folder of the same profile, where it stays encrypted.
    pub fn copy_to(
        &self,
        from: impl AsRef<Path>,
        folder: &Self,
        to: impl AsRef<Path>,
    ) -> io::Result<()> {
        fs::copy(self.path(from)?, folder.path(to)?).map(drop)
    }

    /// Like [`Files::copy_to`], but the file is gone here.
    pub fn move_to(
        &self,
        from: impl AsRef<Path>,
        folder: &Self,
        to: impl AsRef<Path>,
    ) -> io::Result<()> {
        fs::rename(self.path(from)?, folder.path(to)?)
    }

    pub fn remove_file(&self, path: impl AsRef<Path>) -> io::Result<()> {
        fs::remove_file(self.path(path)?)
    }

    pub fn remove_folder(&self, path: impl AsRef<Path>) -> io::Result<()> {
        fs::remove_dir_all(self.path(path)?)
    }

    /// The files and folders in a folder. Leaves out everything else, such as links.
    pub fn entries(&self, path: impl AsRef<Path>) -> io::Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(self.path(path)?)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let name = entry.file_name();
            let name = name.to_str().and_then(|name| match &self.place {
                Place::Readable(_) => Some(name.to_owned()),
                Place::Encrypted(encryption) => encryption.folder.show_name(&encryption.key, name),
            });
            if let Some(name) = name.filter(|_| kind.is_dir() || kind.is_file()) {
                let is_folder = kind.is_dir();
                entries.push(Entry { name, is_folder });
            }
        }
        Ok(entries)
    }

    pub(crate) fn open(&self, path: impl AsRef<Path>) -> io::Result<OpenFile> {
        self.prepare(File::open(self.path(path)?)?, false)
    }

    pub(crate) fn create(&self, path: impl AsRef<Path>) -> io::Result<OpenFile> {
        let mut options = File::options();
        options.read(true).write(true).create(true).truncate(true);
        self.prepare(options.open(self.path(path)?)?, true)
    }

    fn prepare(&self, file: File, can_write: bool) -> io::Result<OpenFile> {
        let disk = Disk(file);
        let content = match &self.place {
            Place::Readable(_) => None,
            Place::Encrypted(encryption) => {
                let content = Content::default();
                content.prepare(&encryption.key, &disk, can_write)?;
                Some(content)
            }
        };
        Ok(OpenFile { disk, content })
    }
}

pub(crate) struct OpenFile {
    pub(crate) disk: Disk,
    /// None if the file is readable.
    content: Option<Content>,
}

impl OpenFile {
    pub(crate) fn size(&self) -> io::Result<u64> {
        match &self.content {
            Some(content) => content.size(&self.disk),
            None => self.disk.size(),
        }
    }

    pub(crate) fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
        match &self.content {
            Some(content) => content.read(&self.disk, buffer, offset),
            None => self.disk.read_at(buffer, offset),
        }
    }

    pub(crate) fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<()> {
        match &self.content {
            Some(content) => content.write(&self.disk, bytes, offset),
            None => self.disk.write_at(bytes, offset),
        }
    }
}

/// A file that only one thread uses, because its position moves.
pub(crate) struct Disk(pub(crate) File);

impl RawFile for Disk {
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
        let mut file = &self.0;
        file.seek(SeekFrom::Start(offset))?;
        let mut length = 0;
        while let Some(rest) = buffer.get_mut(length..).filter(|rest| !rest.is_empty()) {
            match file.read(rest) {
                Ok(0) => break,
                Ok(read) => length += read,
                Err(cause) if cause.kind() == io::ErrorKind::Interrupted => {}
                Err(cause) => return Err(cause),
            }
        }
        Ok(length)
    }

    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<()> {
        let mut file = &self.0;
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(bytes)
    }

    fn size(&self) -> io::Result<u64> {
        Ok(self.0.metadata()?.len())
    }

    fn set_size(&self, size: u64) -> io::Result<()> {
        self.0.set_len(size)
    }
}
