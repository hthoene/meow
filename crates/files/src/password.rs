//! Encrypts the key of a profile with its password.

use std::io;

use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::{
    block::{NONCE_BYTES, TAG_BYTES},
    key::{FileKey, KEY_BYTES, ProfileKey, SecretKey, fill_random},
};

const VERSION: u64 = 1;
/// Guessing passwords has to be expensive. Asking for the right one takes about half a second. The file
/// keeps the cost, so a build for development can do without that and still open every profile.
const COST: Cost = Cost {
    memory_kib: if cfg!(debug_assertions) {
        64
    } else {
        256 * 1024
    },
    passes: 3,
    lanes: 1,
};
/// A damaged file must not ask for more.
const MAX_COST: Cost = Cost {
    memory_kib: 2 * 1024 * 1024,
    passes: 16,
    lanes: 16,
};

/// Why a password did not open or protect a profile.
#[derive(Debug, Error)]
pub enum PasswordError {
    #[error("the password is wrong")]
    Wrong,
    #[error("checking a password needs more memory than there is")]
    NotEnoughMemory,
    #[error("the key of the profile is damaged")]
    Damaged,
    #[error("the files of the profile cannot be used: {0}")]
    Files(#[from] io::Error),
}

/// What it costs to check a password.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cost {
    memory_kib: u32,
    passes: u32,
    lanes: u32,
}

/// The content of the file with the key.
#[derive(Serialize, Deserialize)]
pub(crate) struct LockedKey {
    version: u64,
    cost: Cost,
    salt: [u8; 16],
    nonce: [u8; NONCE_BYTES],
    key: [u8; KEY_BYTES],
    tag: [u8; TAG_BYTES],
}

impl LockedKey {
    pub(crate) fn lock(key: &ProfileKey, password: &str) -> Result<Self, PasswordError> {
        let mut locked = Self {
            version: VERSION,
            cost: COST,
            salt: [0; 16],
            nonce: [0; NONCE_BYTES],
            key: [0; KEY_BYTES],
            tag: [0; TAG_BYTES],
        };
        fill_random(&mut locked.salt)?;
        fill_random(&mut locked.nonce)?;
        let lock = locked.cost.derive(password, locked.salt)?;
        let mut sealed = key.clone();
        locked.tag = lock.seal(locked.nonce, VERSION, &mut **sealed.0)?;
        locked.key = *sealed.reveal();
        Ok(locked)
    }

    pub(crate) fn unlock(&self, password: &str) -> Result<ProfileKey, PasswordError> {
        if self.version != VERSION {
            return Err(PasswordError::Damaged);
        }
        let lock = self.cost.derive(password, self.salt)?;
        let mut sealed = Zeroizing::new([self.key.as_slice(), &self.tag].concat());
        let opened = lock.open(self.nonce, VERSION, &mut sealed);
        let opened = opened.map_err(|_| PasswordError::Wrong)?;
        let mut key = SecretKey::default();
        for (target, byte) in key.iter_mut().zip(opened) {
            *target = *byte;
        }
        Ok(ProfileKey::new(key))
    }
}

impl Cost {
    fn derive(self, password: &str, salt: [u8; 16]) -> Result<FileKey, PasswordError> {
        let is_affordable = self.memory_kib <= MAX_COST.memory_kib
            && self.passes <= MAX_COST.passes
            && self.lanes <= MAX_COST.lanes;
        let parameters = Params::new(self.memory_kib, self.passes, self.lanes, None);
        let Some(parameters) = parameters.ok().filter(|_| is_affordable) else {
            return Err(PasswordError::Damaged);
        };
        let hasher = Argon2::new(Algorithm::Argon2id, Version::V0x13, parameters);
        let mut key = SecretKey::default();
        let derived = hasher.hash_password_into(password.as_bytes(), &salt, &mut **key);
        derived.map_err(|cause| match cause {
            argon2::Error::OutOfMemory => PasswordError::NotEnoughMemory,
            _ => PasswordError::Damaged,
        })?;
        Ok(FileKey::new(&key)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_password_leads_to_the_key() {
        let key = ProfileKey::random().unwrap();
        let locked = LockedKey::lock(&key, "Katze 🐈").unwrap();
        assert_ne!(locked.key, *key.reveal());
        let stored = serde_json::to_vec(&locked).unwrap();
        let mut locked: LockedKey = serde_json::from_slice(&stored).unwrap();
        assert_eq!(locked.unlock("Katze 🐈").unwrap().reveal(), key.reveal());
        let wrong = locked.unlock("Katze");
        assert!(matches!(wrong, Err(PasswordError::Wrong)));
        locked.cost.memory_kib = u32::MAX;
        let damaged = locked.unlock("Katze 🐈");
        assert!(matches!(damaged, Err(PasswordError::Damaged)));
    }
}
