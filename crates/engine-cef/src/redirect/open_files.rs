//! The encrypted files that this process has open.

use std::{
    collections::HashMap,
    io,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

use meow_files::{Content, FileKey, HEADER_BYTES, HandedOver, HeaderStart, RawFile, header_start};

use super::{
    place::Place,
    shared::{self, Name},
};

/// Tells whether two handles lead to the same file, by its disk and its number there.
pub(super) type Identity = (u64, u128);

/// What a handle leads to.
pub(super) struct OpenFile {
    /// None if this process must not use the file. Then every call fails.
    content: Option<Arc<Content>>,
    /// The profile, unless another process opened the file.
    profile: Option<Name>,
    /// Where the next call without an offset reads or writes. Copies of the handle share it.
    position: Mutex<u64>,
    /// Everything goes to the end.
    pub(super) appends: bool,
    pub(super) can_write: bool,
}

impl OpenFile {
    /// Called right after the system opened a file of a protected profile. `is_emptied` says that it
    /// loses its content.
    pub(super) fn new(
        place: &Place,
        identity: Identity,
        file: &impl RawFile,
        appends: bool,
        can_write: bool,
        is_emptied: bool,
    ) -> io::Result<Self> {
        let content = content(identity);
        if is_emptied && can_write {
            content.prepare_emptied(&place.key, file)?;
        } else {
            content.prepare(&place.key, file, can_write)?;
        }
        Ok(Self {
            content: Some(content),
            profile: Some(place.name),
            position: Mutex::new(0),
            appends,
            can_write,
        })
    }

    /// Only for looking at names, dates and sizes.
    #[cfg(windows)]
    pub(super) fn without_content(place: &Place) -> Self {
        Self {
            content: None,
            profile: Some(place.name),
            position: Mutex::new(0),
            appends: false,
            can_write: false,
        }
    }

    #[cfg(windows)]
    pub(super) fn belongs_to(&self, profile: &Name) -> bool {
        self.profile.as_ref() == Some(profile)
    }

    /// Whether both lead to the same file.
    #[cfg(windows)]
    pub(super) fn is_same(&self, other: &Self) -> bool {
        let contents = self.content.as_ref().zip(other.content.as_ref());
        contents.is_some_and(|(one, other)| Arc::ptr_eq(one, other))
    }

    /// Looks at a file from another process. None if it is not encrypted.
    pub(super) fn received(
        identity: Identity,
        file: &impl RawFile,
        appends: bool,
        can_write: bool,
    ) -> Option<Self> {
        let mut start = [0; HEADER_BYTES];
        let length = file.read_at(&mut start, 0).ok()?;
        let HeaderStart::Encrypted(id) = header_start(start.get(..length)?) else {
            return None;
        };
        let received = shared::public().and_then(|public| public.receive(&id));
        let content = received.and_then(|key| {
            let key = FileKey::new(&key).ok()?;
            Some(content_or(identity, || Content::received(id, key)))
        });
        Some(Self {
            content,
            profile: None,
            position: Mutex::new(0),
            appends,
            can_write,
        })
    }

    pub(super) fn content(&self) -> io::Result<&Content> {
        let content = self.content.as_deref();
        content.ok_or_else(|| io::ErrorKind::PermissionDenied.into())
    }

    pub(super) fn position(&self) -> MutexGuard<'_, u64> {
        self.position.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn read(&self, file: &impl RawFile, output: &mut [u8]) -> io::Result<usize> {
        let mut position = self.position();
        let length = self.content()?.read(file, output, *position)?;
        *position += u64::try_from(length).unwrap_or_default();
        Ok(length)
    }

    pub(super) fn write(&self, file: &impl RawFile, bytes: &[u8]) -> io::Result<()> {
        let mut position = self.position();
        if self.appends {
            *position = self.content()?.append(file, bytes)?;
        } else {
            self.content()?.write(file, bytes, *position)?;
        }
        *position += u64::try_from(bytes.len()).unwrap_or_default();
        Ok(())
    }

    /// Returns the new position.
    pub(super) fn seek(&self, file: &impl RawFile, to: Seek) -> io::Result<u64> {
        let mut position = self.position();
        let (base, distance) = match to {
            Seek::Start(distance) => (0, distance),
            Seek::Current(distance) => (*position, distance),
            Seek::End(distance) => (self.content()?.size(file)?, distance),
        };
        let new = base.checked_add_signed(distance);
        *position = new.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(*position)
    }

    /// Tells the process that gets a copy of the handle how to use it.
    pub(super) fn hand_over(&self) -> io::Result<()> {
        let content = self.content()?;
        let (Some(id), Some(name)) = (content.id(), &self.profile) else {
            // The receiver finds what the first process has told about the file, if that is recent.
            return Ok(());
        };
        let key = shared::secret().and_then(|secret| secret.key(name));
        let key = meow_files::ProfileKey::new(key.ok_or(io::ErrorKind::PermissionDenied)?);
        content.share();
        let handed = HandedOver::new(id, &*key.for_file(id)?)?;
        if let Some(public) = shared::public() {
            public.hand_over(&handed);
        }
        Ok(())
    }
}

/// A distance from a point of the file.
#[derive(Clone, Copy)]
pub(super) enum Seek {
    Start(i64),
    Current(i64),
    End(i64),
}

type Contents = HashMap<Identity, Weak<Content>>;

/// All handles of a file share their content.
fn content(identity: Identity) -> Arc<Content> {
    content_or(identity, Content::default)
}

fn content_or(identity: Identity, create: impl FnOnce() -> Content) -> Arc<Content> {
    static CONTENTS: Mutex<Option<Contents>> = Mutex::new(None);
    const MAX_UNUSED: usize = 1024;
    let mut contents = CONTENTS.lock().unwrap_or_else(PoisonError::into_inner);
    let contents = contents.get_or_insert_default();
    if let Some(known) = contents.get(&identity).and_then(Weak::upgrade) {
        return known;
    }
    if contents.len() == contents.capacity().max(MAX_UNUSED) {
        contents.retain(|_, content| content.strong_count() > 0);
    }
    let content = Arc::new(create());
    contents.insert(identity, Arc::downgrade(&content));
    content
}

/// Files by the number of their handle. Most handles are something else, so finding that out has to be
/// fast.
pub(super) struct Table<T, const LENGTH: usize> {
    is_used: [AtomicBool; LENGTH],
    files: [RwLock<Option<Arc<T>>>; LENGTH],
}

impl<T, const LENGTH: usize> Table<T, LENGTH> {
    pub(super) const fn new() -> Self {
        Self {
            is_used: [const { AtomicBool::new(false) }; LENGTH],
            files: [const { RwLock::new(None) }; LENGTH],
        }
    }

    pub(super) fn get(&self, index: usize) -> Option<Arc<T>> {
        if !self.is_used.get(index)?.load(Relaxed) {
            return None;
        }
        let file = self.files.get(index)?.read();
        file.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Fails for handles beyond the end of the table.
    pub(super) fn set(&self, index: usize, file: Arc<T>) -> io::Result<()> {
        let (Some(is_used), Some(place)) = (self.is_used.get(index), self.files.get(index)) else {
            return Err(io::ErrorKind::QuotaExceeded.into());
        };
        *place.write().unwrap_or_else(PoisonError::into_inner) = Some(file);
        is_used.store(true, Relaxed);
        Ok(())
    }

    /// Called before a handle is closed, because the system may use its number again right after.
    pub(super) fn remove(&self, index: usize) {
        /// Others hold the lock only for a moment, except in a copy of this process that is about to
        /// start another program. There they are gone, and what is left does no harm.
        const ATTEMPTS: usize = 1000;
        let (Some(is_used), Some(place)) = (self.is_used.get(index), self.files.get(index)) else {
            return;
        };
        if !is_used.swap(false, Relaxed) {
            return;
        }
        for _ in 0..ATTEMPTS {
            if let Ok(mut place) = place.try_write() {
                let file = place.take();
                drop(place);
                // Can take longer, so without the lock.
                drop(file);
                return;
            }
            std::thread::yield_now();
        }
    }

    #[cfg(windows)]
    pub(super) fn any(&self, is_wanted: impl Fn(&T) -> bool) -> bool {
        (0..LENGTH).any(|index| self.get(index).is_some_and(|file| is_wanted(&file)))
    }
}
