//! Protects secrets, such as the key of a file, for the user who is signed in to the system.

#[cfg(unix)]
pub(crate) mod wrapping;

use std::{fmt, io};

use thiserror::Error;
use zeroize::Zeroizing;

use crate::system;

/// The first byte of a protected secret says how to open it. Files contain it, so it never changes.
pub(crate) mod kind {
    /// The data protection of Windows encrypted the secret itself.
    pub(crate) const WINDOWS: u8 = 1;
    /// Encrypted with a key that the system keeps for Meow.
    pub(crate) const STORED_KEY: u8 = 2;
    /// Encrypted with a key that is part of Meow.
    pub(crate) const FIXED_KEY: u8 = 3;
}

/// How well a secret is protected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    /// Only this user of this system can open it.
    System,
    /// Whoever can read the file and knows Meow can open it. Chromium does the same where the system
    /// keeps no keys.
    Weak,
}

/// Can be stored where others may read it, as far as [`Protection`] says.
pub struct ProtectedSecret {
    pub bytes: Vec<u8>,
    pub protection: Protection,
}

/// Overwrites itself at the end.
pub struct OpenedSecret {
    pub secret: Zeroizing<Vec<u8>>,
    /// Protecting the secret again may lead to a better one than [`Protection::Weak`].
    pub protection: Protection,
}

/// Why a secret stays closed. None of them is a reason to overwrite it: the user may go back to the
/// system or the program that has the key.
#[derive(Debug, Error)]
pub enum SecretError {
    /// It may work later.
    #[error("the system does not hand out its keys now")]
    Unavailable(#[source] io::Error),
    /// Another user or another system protected the secret, or the system lost its key.
    #[error("the system does not have the key of this secret")]
    Lost,
    #[error("this is not a protected secret")]
    Damaged,
    #[error("the system has no random numbers")]
    NoRandom,
}

/// Protects a secret with what the system offers for that. Never asks the user on Linux.
///
/// Waits for the system: some seconds at most on Linux, and until the user answers on macOS if that asks
/// whether Meow may use its keychain. So it needs a thread of its own.
pub fn protect_secret(secret: &[u8]) -> Result<ProtectedSecret, SecretError> {
    system::protect_secret(secret)
}

/// Opens what [`protect_secret`] returned, and waits like it.
pub fn open_secret(protected: &[u8]) -> Result<OpenedSecret, SecretError> {
    system::open_secret(protected)
}

impl fmt::Debug for ProtectedSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ProtectedSecret({:?}, ..)", self.protection)
    }
}

impl fmt::Debug for OpenedSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "OpenedSecret({:?}, ..)", self.protection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anything_else_is_damaged() {
        for other in [&[][..], &[0], b"something else"] {
            assert!(matches!(open_secret(other), Err(SecretError::Damaged)));
        }
    }

    #[test]
    fn a_secret_of_another_system_is_lost() {
        let other = if cfg!(windows) {
            kind::STORED_KEY
        } else {
            kind::WINDOWS
        };
        let opened = open_secret(&[other, 1, 2, 3]);
        assert!(matches!(opened, Err(SecretError::Lost)));
    }
}
