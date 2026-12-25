//! Lets the system keep a secret for the user.

use std::io;

use zeroize::Zeroizing;

/// Protects secrets so that only the same user can open them again. Both functions can wait for the system,
/// so they need a thread of their own. A failure is never a reason to throw the secret away.
pub trait Secrets: Sync {
    /// Returns what can be stored where others may read it.
    fn protect(&self, secret: &[u8]) -> io::Result<ProtectedSecret>;
    fn open(&self, protected: &[u8]) -> io::Result<OpenedSecret>;
}

/// The result of [`Secrets::protect`].
#[derive(Debug)]
pub struct ProtectedSecret {
    pub bytes: Vec<u8>,
}

/// The result of [`Secrets::open`]. `Debug` hides it to keep it out of logs.
pub struct OpenedSecret {
    pub secret: Zeroizing<Vec<u8>>,
    /// Whether protecting it again may lead to something better, because the system offered nothing then.
    pub is_weak: bool,
}

impl std::fmt::Debug for OpenedSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("OpenedSecret(..)")
    }
}

/// Stands in for the system in tests, which must not ask that of the developer.
#[cfg(test)]
pub(crate) struct TestSecrets;

#[cfg(test)]
impl Secrets for TestSecrets {
    fn protect(&self, secret: &[u8]) -> io::Result<ProtectedSecret> {
        let bytes = secret.iter().map(|byte| byte ^ 0x55).collect();
        Ok(ProtectedSecret { bytes })
    }

    fn open(&self, protected: &[u8]) -> io::Result<OpenedSecret> {
        let secret = protected.iter().map(|byte| byte ^ 0x55).collect();
        Ok(OpenedSecret {
            secret: Zeroizing::new(secret),
            is_weak: false,
        })
    }
}
