//! Has the system protect what Meow has to keep secret.

use std::io::{self, ErrorKind};

use meow_core::{OpenedSecret, ProtectedSecret, Secrets};
use meow_platform::{Protection, SecretError};

pub(super) struct SystemSecrets;

impl Secrets for SystemSecrets {
    fn protect(&self, secret: &[u8]) -> io::Result<ProtectedSecret> {
        let protected = meow_platform::protect_secret(secret).map_err(describe)?;
        Ok(ProtectedSecret {
            bytes: protected.bytes,
        })
    }

    fn open(&self, protected: &[u8]) -> io::Result<OpenedSecret> {
        let opened = meow_platform::open_secret(protected).map_err(describe)?;
        Ok(OpenedSecret {
            secret: opened.secret,
            is_weak: matches!(opened.protection, Protection::Weak),
        })
    }
}

fn describe(error: SecretError) -> io::Error {
    match error {
        SecretError::Unavailable(cause) => cause,
        SecretError::Lost => ErrorKind::PermissionDenied.into(),
        SecretError::Damaged => ErrorKind::InvalidData.into(),
        SecretError::NoRandom => io::Error::other(error),
    }
}
