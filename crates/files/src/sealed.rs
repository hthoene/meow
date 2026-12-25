//! Seals contents that must stay secret even where the folder around them is readable.

use std::io;

use zeroize::Zeroizing;

use crate::{
    block::{NONCE_BYTES, TAG_BYTES},
    key::{FileKey, SecretKey, broken, fill_random},
};

/// Encrypts whole contents at once. Each one has a number, so that nobody can exchange them.
#[derive(Debug)]
pub struct Sealer(FileKey);

impl Sealer {
    /// A key that nobody else has.
    pub fn random_key() -> io::Result<SecretKey> {
        let mut key = SecretKey::default();
        fill_random(&mut **key)?;
        Ok(key)
    }

    pub fn new(key: &SecretKey) -> io::Result<Self> {
        FileKey::new(key).map(Self)
    }

    pub fn seal(&self, number: u64, text: &[u8]) -> io::Result<Vec<u8>> {
        let mut nonce = [0; NONCE_BYTES];
        fill_random(&mut nonce)?;
        let mut sealed = Vec::with_capacity(NONCE_BYTES + text.len() + TAG_BYTES);
        sealed.extend(nonce);
        sealed.extend(text);
        let tag = match sealed.get_mut(NONCE_BYTES..) {
            Some(text) => self.0.seal(nonce, number, text)?,
            None => return Err(broken()),
        };
        sealed.extend(tag);
        Ok(sealed)
    }

    /// Fails if anyone changed what [`Sealer::seal`] returned.
    pub fn open(&self, number: u64, sealed: &[u8]) -> io::Result<Zeroizing<Vec<u8>>> {
        let (nonce, rest) = sealed.split_first_chunk().ok_or_else(broken)?;
        let mut rest = Zeroizing::new(rest.to_vec());
        let size = self.0.open(*nonce, number, &mut rest)?.len();
        rest.truncate(size);
        Ok(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_key_and_number_open_a_content() {
        let key = Sealer::random_key().unwrap();
        let sealer = Sealer::new(&key).unwrap();
        let closed = sealer.seal(3, b"secret").unwrap();
        assert!(!closed.windows(6).any(|part| part == b"secret"));
        assert_eq!(**sealer.open(3, &closed).unwrap(), *b"secret");
        assert!(sealer.open(4, &closed).is_err());
        assert!(sealer.open(3, &closed[1..]).is_err());
        assert!(sealer.open(3, b"short").is_err());
        let other = Sealer::new(&Sealer::random_key().unwrap()).unwrap();
        assert!(other.open(3, &closed).is_err());
    }
}
