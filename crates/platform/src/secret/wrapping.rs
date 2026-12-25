//! Encrypts secrets with a key that the system keeps for Meow, for systems that keep only short ones.
//!
//! A protected secret names its key. A system that lost the key and got a new one is thereby told from
//! one that has the right key but a damaged secret.

use std::io;

use aes_siv::{KeyInit, siv::Aes128Siv};
use ring::rand::{SecureRandom, SystemRandom};
use zeroize::Zeroizing;

use super::{OpenedSecret, ProtectedSecret, Protection, SecretError, kind};

const KEY_BYTES: usize = 32;
const NAME_BYTES: usize = 16;
/// Protects only from someone who looks at a file by chance.
const FIXED_KEY: &[u8; KEY_BYTES] = b"everyone can read this in Meow's";

/// A key that the system keeps. On the heap, because moving it would leave copies on the stack.
pub(crate) struct Key(Box<Zeroizing<[u8; KEY_BYTES]>>);

impl Key {
    fn random() -> Result<Self, SecretError> {
        let mut key = Self(Box::default());
        let filled = SystemRandom::new().fill(&mut **key.0);
        filled.map_err(|_| SecretError::NoRandom)?;
        Ok(key)
    }

    /// None if the system kept something else.
    pub(crate) fn new(bytes: &[u8]) -> Option<Self> {
        let mut key = Self(Box::default());
        (bytes.len() == KEY_BYTES).then(|| key.0.copy_from_slice(bytes))?;
        Some(key)
    }

    /// Only for the system.
    pub(crate) fn reveal(&self) -> &[u8] {
        &**self.0
    }

    /// Tells keys apart without telling anything about them.
    fn name(&self) -> Result<Vec<u8>, SecretError> {
        encrypt(&self.0, "name", &[])
    }
}

/// Where the system keeps keys.
pub(crate) trait KeyStore {
    fn keys(&mut self) -> Result<FoundKeys, SecretError>;

    /// Adds a key next to the existing ones and never replaces one.
    fn add(&mut self, key: &Key) -> Result<(), SecretError>;
}

pub(crate) struct FoundKeys {
    pub(crate) keys: Vec<Key>,
    /// Whether there cannot be others, for example in a place that is locked.
    pub(crate) complete: bool,
}

/// `connect` is only called if the system is needed.
pub(crate) fn protect<Store: KeyStore>(
    connect: impl FnOnce() -> Result<Store, SecretError>,
    secret: &[u8],
) -> Result<ProtectedSecret, SecretError> {
    let key = match connect().and_then(|mut store| key_for_new(&mut store)) {
        Ok(key) => key,
        Err(SecretError::NoRandom) => return Err(SecretError::NoRandom),
        Err(_) => None,
    };
    let Some(key) = key else {
        let encrypted = encrypt(FIXED_KEY, "secret", secret)?;
        return Ok(ProtectedSecret {
            bytes: [&[kind::FIXED_KEY], &*encrypted].concat(),
            protection: Protection::Weak,
        });
    };
    let encrypted = encrypt(&key.0, "secret", secret)?;
    Ok(ProtectedSecret {
        bytes: [&[kind::STORED_KEY], &*key.name()?, &*encrypted].concat(),
        protection: Protection::System,
    })
}

/// None if there may be a key already that the system does not show now.
fn key_for_new(store: &mut impl KeyStore) -> Result<Option<Key>, SecretError> {
    let mut found = store.keys()?;
    if found.keys.is_empty() && found.complete {
        store.add(&Key::random()?)?;
        // Another Meow may have been faster. What counts is what the system hands out from now on.
        found = store.keys()?;
    }
    Ok(found.keys.into_iter().next())
}

pub(crate) fn open<Store: KeyStore>(
    connect: impl FnOnce() -> Result<Store, SecretError>,
    protected: &[u8],
) -> Result<OpenedSecret, SecretError> {
    let (kind, rest) = protected.split_first().ok_or(SecretError::Damaged)?;
    let (secret, protection) = match *kind {
        kind::STORED_KEY => {
            let parts = rest.split_at_checked(NAME_BYTES);
            let (name, encrypted) = parts.ok_or(SecretError::Damaged)?;
            let key = key_with_name(&mut connect()?, name)?;
            (decrypt(&key.0, encrypted)?, Protection::System)
        }
        kind::FIXED_KEY => (decrypt(FIXED_KEY, rest)?, Protection::Weak),
        kind::WINDOWS => return Err(SecretError::Lost),
        _ => return Err(SecretError::Damaged),
    };
    Ok(OpenedSecret { secret, protection })
}

fn key_with_name(store: &mut impl KeyStore, name: &[u8]) -> Result<Key, SecretError> {
    let found = store.keys()?;
    for key in found.keys {
        if key.name()? == name {
            return Ok(key);
        }
    }
    if found.complete {
        return Err(SecretError::Lost);
    }
    let locked = io::Error::other("the key may be in a place that is locked");
    Err(SecretError::Unavailable(locked))
}

/// `purpose` makes sure that nobody can use the result for something else.
fn encrypt(key: &[u8; KEY_BYTES], purpose: &str, text: &[u8]) -> Result<Vec<u8>, SecretError> {
    let encrypted = Aes128Siv::new(key.into()).encrypt([purpose.as_bytes()], text);
    encrypted.map_err(|_| SecretError::Damaged)
}

fn decrypt(key: &[u8; KEY_BYTES], encrypted: &[u8]) -> Result<Zeroizing<Vec<u8>>, SecretError> {
    let secret = Aes128Siv::new(key.into()).decrypt([b"secret"], encrypted);
    secret.map(Zeroizing::new).map_err(|_| SecretError::Damaged)
}

#[cfg(test)]
mod tests;
