//! The random key of a profile and what follows from it.

use std::{fmt, hint::black_box, io};

use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    hkdf::{HKDF_SHA256, KeyType, Prk, Salt},
    rand::{SecureRandom, SystemRandom},
};
use zeroize::Zeroizing;

use crate::block::{NONCE_BYTES, TAG_BYTES};

pub(crate) const KEY_BYTES: usize = 32;

/// Identifies a file. Random, and only readable for whoever may read the file.
pub type FileId = [u8; 24];

/// Overwrites itself at the end. It is on the heap because moving it would leave copies on the stack.
pub type SecretKey = Box<Zeroizing<[u8; KEY_BYTES]>>;

/// Encrypts all files of a profile. It never changes and is stored encrypted with the password.
#[derive(Clone)]
pub struct ProfileKey(pub(crate) SecretKey);

impl ProfileKey {
    pub(crate) fn random() -> io::Result<Self> {
        let mut key = SecretKey::default();
        fill_random(&mut **key)?;
        Ok(Self(key))
    }

    pub fn new(key: SecretKey) -> Self {
        Self(key)
    }

    /// For handing the key to another process of Meow. It must not get anywhere else.
    pub fn reveal(&self) -> &[u8; KEY_BYTES] {
        &self.0
    }

    /// The key for the names of files.
    pub(crate) fn for_names(&self) -> io::Result<SecretKey> {
        derive(&**self.0, &[b"names"])
    }

    /// A digest of a name that is too long to be encrypted.
    pub(crate) fn for_long_name(&self, name: &str) -> io::Result<SecretKey> {
        derive(&**self.0, &[b"long name", name.as_bytes()])
    }

    pub fn for_file(&self, id: &FileId) -> io::Result<SecretKey> {
        derive(&**self.0, &[b"file", id])
    }
}

impl fmt::Debug for ProfileKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ProfileKey(..)")
    }
}

/// The key of a file, ready for use.
pub struct FileKey(Box<LessSafeKey>);

impl FileKey {
    pub fn new(key: &[u8; KEY_BYTES]) -> io::Result<Self> {
        without_traces(|| {
            let key = UnboundKey::new(&AES_256_GCM, key).map_err(|_| broken())?;
            Ok(Self(Box::new(LessSafeKey::new(key))))
        })
    }

    /// Encrypts `text` in place. `position` makes sure that nobody can move it.
    pub(crate) fn seal(
        &self,
        nonce: [u8; NONCE_BYTES],
        position: u64,
        text: &mut [u8],
    ) -> io::Result<[u8; TAG_BYTES]> {
        let nonce = Nonce::assume_unique_for_key(nonce);
        let position = Aad::from(position.to_le_bytes());
        let tag = self.0.seal_in_place_separate_tag(nonce, position, text);
        let tag = tag.map_err(|_| broken())?;
        tag.as_ref().try_into().map_err(|_| broken())
    }

    /// Decrypts what [`FileKey::seal`] returned, with its tag at the end.
    pub(crate) fn open<'a>(
        &self,
        nonce: [u8; NONCE_BYTES],
        position: u64,
        sealed: &'a mut [u8],
    ) -> io::Result<&'a [u8]> {
        let nonce = Nonce::assume_unique_for_key(nonce);
        let position = Aad::from(position.to_le_bytes());
        let text = self.0.open_in_place(nonce, position, sealed);
        text.map(|text| &*text).map_err(|_| broken())
    }
}

/// Overwrites the key, which `ring` does not do.
impl Drop for FileKey {
    fn drop(&mut self) {
        if let Ok(empty) = UnboundKey::new(&AES_256_GCM, &[0; KEY_BYTES]) {
            *self.0 = LessSafeKey::new(empty);
            // Otherwise the compiler could leave it out, because nobody reads it again.
            black_box(&self.0);
        }
    }
}

impl fmt::Debug for FileKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("FileKey(..)")
    }
}

/// The key of a single file on its way to another process that got a handle of the file, for example
/// the one of a page. It can lie where every process may read it: only the identifier leads to the
/// key, and that is in the file.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HandedOver {
    /// Where the receiver finds it.
    pub label: [u8; 16],
    pub hidden_key: [u8; KEY_BYTES],
}

impl HandedOver {
    pub fn new(id: &FileId, key: &[u8; KEY_BYTES]) -> io::Result<Self> {
        let mut hidden_key = *key;
        apply_mask(id, &mut hidden_key)?;
        Ok(Self {
            label: Self::label(id)?,
            hidden_key,
        })
    }

    pub fn label(id: &FileId) -> io::Result<[u8; 16]> {
        let mut label = [0; 16];
        expand(id, &[b"label"], &mut label)?;
        Ok(label)
    }

    pub fn key(&self, id: &FileId) -> io::Result<SecretKey> {
        let mut key = Box::new(Zeroizing::new(self.hidden_key));
        apply_mask(id, &mut key)?;
        Ok(key)
    }
}

impl fmt::Debug for HandedOver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("HandedOver(..)")
    }
}

/// Hides a key, or shows it again. The mask is as long as the key and used for this one only.
fn apply_mask(id: &FileId, key: &mut [u8; KEY_BYTES]) -> io::Result<()> {
    let mask = derive(id, &[b"mask"])?;
    for (key, mask) in key.iter_mut().zip(mask.iter()) {
        *key ^= mask;
    }
    Ok(())
}

fn derive(secret: &[u8], purpose: &[&[u8]]) -> io::Result<SecretKey> {
    let mut key = SecretKey::default();
    without_traces(|| expand(secret, purpose, &mut **key))?;
    Ok(key)
}

fn expand(secret: &[u8], purpose: &[&[u8]], output: &mut [u8]) -> io::Result<()> {
    struct Length(usize);
    impl KeyType for Length {
        fn len(&self) -> usize {
            self.0
        }
    }
    let extracted: Prk = Salt::new(HKDF_SHA256, b"Meow profile").extract(secret);
    extracted
        .expand(purpose, Length(output.len()))
        .and_then(|expanded| expanded.fill(output))
        .map_err(|_| broken())
}

/// Runs what computes with a key and overwrites the part of the stack that it used, because the
/// libraries leave keys there.
pub(crate) fn without_traces<T>(compute: impl FnOnce() -> T) -> T {
    #[inline(never)]
    fn run<T>(compute: impl FnOnce() -> T) -> T {
        compute()
    }
    #[inline(never)]
    fn overwrite() {
        black_box(&mut [0_u8; 8 * 1024]);
    }
    let result = run(compute);
    overwrite();
    result
}

pub(crate) fn fill_random(bytes: &mut [u8]) -> io::Result<()> {
    let filled = SystemRandom::new().fill(bytes);
    filled.map_err(|_| io::Error::other("the system has no random numbers"))
}

/// Something is not what this key encrypted.
pub(crate) fn broken() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handed_over_key_needs_the_identifier_of_its_file() {
        let profile = ProfileKey::random().unwrap();
        let (id, other) = ([1; 24], [2; 24]);
        let key = profile.for_file(&id).unwrap();
        let handed = HandedOver::new(&id, &key).unwrap();
        assert_eq!(handed.label, HandedOver::label(&id).unwrap());
        assert_eq!(handed.key(&id).unwrap(), key);
        assert_ne!(handed.key(&other).unwrap(), key);
        assert_ne!(handed.hidden_key, **key);
        assert_ne!(profile.for_file(&other).unwrap(), key);
    }
}
