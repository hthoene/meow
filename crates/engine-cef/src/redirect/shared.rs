//! Memory that all processes of Meow share. It tells them about open protected profiles.
//!
//! The main process creates it before it starts the others, and only that one can write. Each process
//! keeps only the part it needs, before it handles anything from a website:
//!
//! - [`Public`] is for everyone. A process that gets a handle of an encrypted file finds the key of
//!   this one file there.
//! - [`Secret`] has the keys of the profiles. Besides the main process, only the ones that open files of
//!   a profile by their path need it.
//!
//! Everything is atomic, because the processes know nothing about each other.

use std::{
    io,
    sync::{
        Mutex, OnceLock, PoisonError,
        atomic::{
            AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
            fence,
        },
    },
};

use meow_files::{FileId, HandedOver, SecretKey};

/// Handles are opened by the receiver at once, so far fewer than this wait at the same time.
const HANDED_OVER: usize = 8192;
/// Where to look for an entry, counted from the first possible place.
const NEIGHBOURS: usize = 16;
const PROFILES: usize = 64;
const MAX_PATH_BYTES: usize = 4096;
const MAX_NAME_BYTES: usize = 32;

pub(super) type Name = [u8; MAX_NAME_BYTES];

#[repr(C)]
pub(super) struct Public {
    /// Not 0 once a protected profile was open. Until then, all calls go straight to the system.
    is_active: AtomicU64,
    handed_over: [HandedSlot; HANDED_OVER],
}

#[repr(C)]
struct HandedSlot {
    /// Odd while it changes.
    version: AtomicU64,
    label: Bytes<2>,
    hidden_key: Bytes<4>,
    /// Grows with every file that is handed over.
    used: AtomicU64,
}

#[repr(C)]
pub(super) struct Secret {
    /// The folder with all profiles as Chromium knows it, and the one with the protected ones.
    folders: [Path; 2],
    profiles: [ProfileSlot; PROFILES],
}

#[repr(C)]
struct Path {
    length: AtomicU64,
    text: Bytes<{ MAX_PATH_BYTES / 8 }>,
}

#[repr(C)]
struct ProfileSlot {
    /// Changes with every use of the slot. Odd while a profile is in it.
    version: AtomicU64,
    /// The name of its folder.
    name: Bytes<{ MAX_NAME_BYTES / 8 }>,
    key: Bytes<4>,
}

#[repr(C)]
struct Bytes<const WORDS: usize>([AtomicU64; WORDS]);

impl<const WORDS: usize> Bytes<WORDS> {
    fn store(&self, bytes: &[u8]) {
        let mut words = bytes.chunks(8);
        for target in &self.0 {
            let mut word = [0; 8];
            for (target, byte) in word.iter_mut().zip(words.next().unwrap_or_default()) {
                *target = *byte;
            }
            target.store(u64::from_ne_bytes(word), Relaxed);
        }
    }

    fn load(&self, bytes: &mut [u8]) {
        for (word, target) in self.0.iter().zip(bytes.chunks_mut(8)) {
            let word = word.load(Relaxed).to_ne_bytes();
            for (target, byte) in target.iter_mut().zip(word) {
                *target = byte;
            }
        }
    }
}

impl Public {
    pub(super) fn is_active(&self) -> bool {
        self.is_active.load(Acquire) != 0
    }

    pub(super) fn activate(&self) {
        self.is_active.store(1, Release);
    }

    /// Lets the receiver of a handle use the file.
    pub(super) fn hand_over(&self, handed: &HandedOver) {
        static COUNT: Mutex<u64> = Mutex::new(0);
        let mut count = COUNT.lock().unwrap_or_else(PoisonError::into_inner);
        *count += 1;
        let places = || self.places(&handed.label);
        // It must not change, because somebody could be reading it right now.
        if let Some(known) = places().find(|slot| slot.has(&handed.label)) {
            known.used.store(*count, Relaxed);
            return;
        }
        // Free ones were never used. Nobody waits any more for the oldest.
        if let Some(slot) = places().min_by_key(|slot| slot.used.load(Relaxed)) {
            let version = slot.version.load(Relaxed);
            slot.version.store(version + 1, Relaxed);
            fence(Release);
            slot.label.store(&handed.label);
            slot.hidden_key.store(&handed.hidden_key);
            slot.used.store(*count, Relaxed);
            slot.version.store(version + 2, Release);
        }
    }

    /// The key of a file that another process handed over.
    pub(super) fn receive(&self, id: &FileId) -> Option<SecretKey> {
        let label = HandedOver::label(id).ok()?;
        self.places(&label).find_map(|slot| {
            let version = slot.version.load(Acquire);
            if version % 2 != 0 || !slot.has(&label) {
                return None;
            }
            let mut hidden_key = [0; 32];
            slot.hidden_key.load(&mut hidden_key);
            fence(Acquire);
            let is_same = slot.version.load(Relaxed) == version;
            let key = HandedOver { label, hidden_key }.key(id).ok()?;
            is_same.then_some(key)
        })
    }

    fn places(&self, label: &[u8; 16]) -> impl Iterator<Item = &HandedSlot> {
        let first = u16::from_ne_bytes([label[0], label[1]]);
        let slots = self.handed_over.iter().cycle();
        slots
            .skip(usize::from(first) % HANDED_OVER)
            .take(NEIGHBOURS)
    }
}

impl HandedSlot {
    fn has(&self, label: &[u8; 16]) -> bool {
        let mut known = [0; 16];
        self.label.load(&mut known);
        known == *label
    }
}

impl Secret {
    pub(super) fn set_folders(&self, folders: [&str; 2]) -> io::Result<()> {
        for (target, folder) in self.folders.iter().zip(folders) {
            let length = u64::try_from(folder.len()).unwrap_or(u64::MAX);
            if folder.len() > MAX_PATH_BYTES {
                return Err(io::ErrorKind::InvalidFilename.into());
            }
            target.text.store(folder.as_bytes());
            target.length.store(length, Release);
        }
        Ok(())
    }

    pub(super) fn folders(&self) -> [String; 2] {
        self.folders.each_ref().map(|folder| {
            let length = usize::try_from(folder.length.load(Acquire)).unwrap_or_default();
            let mut text = vec![0; MAX_PATH_BYTES];
            folder.text.load(&mut text);
            text.truncate(length);
            String::from_utf8(text).unwrap_or_default()
        })
    }

    /// Lets the processes with this part use the files of a profile. Fails if too many are open.
    pub(super) fn add_profile(&self, name: &Name, key: &[u8; 32]) -> io::Result<()> {
        self.remove_profile(name);
        let is_free = |slot: &&ProfileSlot| slot.version.load(Relaxed).is_multiple_of(2);
        let slot = self.profiles.iter().find(is_free);
        let slot = slot.ok_or(io::ErrorKind::QuotaExceeded)?;
        slot.name.store(name);
        slot.key.store(key);
        slot.version.fetch_add(1, Release);
        Ok(())
    }

    /// Overwrites the key.
    pub(super) fn remove_profile(&self, name: &Name) {
        for slot in &self.profiles {
            if slot.has(name) {
                slot.version.fetch_add(1, Relaxed);
                fence(Release);
                slot.key.store(&[]);
                slot.name.store(&[]);
            }
        }
    }

    /// The key of an open protected profile.
    pub(super) fn key(&self, name: &Name) -> Option<SecretKey> {
        self.profiles.iter().find_map(|slot| {
            let version = slot.version.load(Acquire);
            if !slot.has(name) {
                return None;
            }
            let mut key = SecretKey::default();
            slot.key.load(&mut **key);
            fence(Acquire);
            // Otherwise the profile was just closed.
            (slot.version.load(Relaxed) == version).then_some(key)
        })
    }
}

impl ProfileSlot {
    fn has(&self, name: &Name) -> bool {
        let mut known = [0; MAX_NAME_BYTES];
        self.name.load(&mut known);
        !self.version.load(Acquire).is_multiple_of(2) && known == *name
    }
}

/// A name as it is stored. None if it cannot be one of a profile.
pub(super) fn name(text: &str) -> Option<Name> {
    let mut name = [0; MAX_NAME_BYTES];
    let target = name.get_mut(..text.len())?;
    target.copy_from_slice(text.as_bytes());
    Some(name)
}

/// Systems map memory at multiples of this only.
const ALIGNMENT: usize = 64 * 1024;
pub(super) const SECRET_OFFSET: usize = size_of::<Public>().next_multiple_of(ALIGNMENT);
pub(super) const ALL_BYTES: usize = SECRET_OFFSET + size_of::<Secret>();

/// The parts that this process keeps. They stay until it ends.
static PUBLIC: OnceLock<&'static Public> = OnceLock::new();
static SECRET: OnceLock<&'static Secret> = OnceLock::new();

pub(super) fn keep(public: &'static Public, secret: Option<&'static Secret>) {
    // Each process does this once.
    let _is_first = PUBLIC.set(public).is_ok();
    if let Some(secret) = secret {
        let _is_first = SECRET.set(secret).is_ok();
    }
}

/// None as long as no protected profile was open, so that others cost nothing.
pub(super) fn active() -> Option<&'static Public> {
    PUBLIC.get().copied().filter(|public| public.is_active())
}

pub(super) fn public() -> Option<&'static Public> {
    PUBLIC.get().copied()
}

pub(super) fn secret() -> Option<&'static Secret> {
    SECRET.get().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots<T, const LENGTH: usize>(create: fn() -> T) -> Box<[T; LENGTH]> {
        let slots: Vec<_> = std::iter::repeat_with(create).take(LENGTH).collect();
        slots.try_into().ok().unwrap()
    }

    fn bytes<const WORDS: usize>() -> Bytes<WORDS> {
        Bytes([const { AtomicU64::new(0) }; WORDS])
    }

    fn public() -> Public {
        Public {
            is_active: AtomicU64::new(0),
            handed_over: *slots(|| HandedSlot {
                version: AtomicU64::new(0),
                label: bytes(),
                hidden_key: bytes(),
                used: AtomicU64::new(0),
            }),
        }
    }

    #[test]
    fn a_handed_over_key_is_found_by_the_file_only() {
        let public = public();
        let id = |number: u16| {
            let mut id = FileId::default();
            id[..2].copy_from_slice(&number.to_ne_bytes());
            id
        };
        for number in 0..3000_u16 {
            let key = [number.to_ne_bytes()[0]; 32];
            let handed = HandedOver::new(&id(number), &key).unwrap();
            public.hand_over(&handed);
            assert_eq!(**public.receive(&id(number)).unwrap(), key);
        }
        assert!(public.receive(&id(3000)).is_none());
    }

    #[test]
    fn a_file_that_is_handed_over_again_stays_readable() {
        let public = public();
        let handed = HandedOver::new(&FileId::default(), &[7; 32]).unwrap();
        public.hand_over(&handed);
        let version = |public: &Public| -> u64 {
            let versions = public.handed_over.iter();
            versions.map(|slot| slot.version.load(Relaxed)).sum()
        };
        let before = version(&public);
        public.hand_over(&handed);
        assert_eq!(version(&public), before);
        // Newer files take the places of older ones only.
        for number in 1..200_u8 {
            let mut id = FileId::default();
            id[23] = number;
            let mut other = HandedOver::new(&id, &[number; 32]).unwrap();
            other.label[..2].copy_from_slice(&handed.label[..2]);
            public.hand_over(&handed);
            public.hand_over(&other);
        }
        assert_eq!(**public.receive(&FileId::default()).unwrap(), [7; 32]);
    }

    #[test]
    fn a_closed_profile_leaves_no_key() {
        let secret = Secret {
            folders: [const {
                Path {
                    length: AtomicU64::new(0),
                    text: Bytes([const { AtomicU64::new(0) }; MAX_PATH_BYTES / 8]),
                }
            }; 2],
            profiles: *slots(|| ProfileSlot {
                version: AtomicU64::new(0),
                name: bytes(),
                key: bytes(),
            }),
        };
        secret.set_folders(["/a", "/b c"]).unwrap();
        assert_eq!(secret.folders(), ["/a", "/b c"]);
        let (first, second) = (name("profile-1").unwrap(), name("profile-2").unwrap());
        secret.add_profile(&first, &[1; 32]).unwrap();
        secret.add_profile(&second, &[2; 32]).unwrap();
        assert_eq!(**secret.key(&first).unwrap(), [1; 32]);
        secret.remove_profile(&first);
        assert!(secret.key(&first).is_none());
        assert_eq!(**secret.key(&second).unwrap(), [2; 32]);
        let mut key = [9; 32];
        secret.profiles[0].key.load(&mut key);
        assert_eq!(key, [0; 32]);
        assert!(name(&"x".repeat(33)).is_none());
    }
}
