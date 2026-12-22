//! Hides the names of files. The same name always leads to the same hidden one, so files can be found.

use std::io;

use aes_siv::{KeyInit, siv::Aes128Siv};

use crate::key::{KEY_BYTES, ProfileKey, broken, without_traces};

/// Letters that no system confuses, in lower case only because Windows ignores the case.
const LETTERS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
const BITS: u32 = 5;
/// The hidden form is longer, and no system allows more than 255 bytes.
const MAX_BYTES: usize = 143;
/// No letter of the normal form.
const LONG: char = '0';

impl ProfileKey {
    pub(crate) fn hide_name(&self, name: &str) -> io::Result<HiddenName> {
        if name.len() > MAX_BYTES {
            let digest = encode(&**self.for_long_name(name)?);
            return Ok(HiddenName::Long(format!("{LONG}{digest}")));
        }
        Ok(HiddenName::Complete(encode(&self.encrypt_name(name)?)))
    }

    /// Encrypts the name in the same way every time.
    pub(crate) fn encrypt_name(&self, name: &str) -> io::Result<Vec<u8>> {
        let key = self.for_names()?;
        let encrypted = without_traces(|| cipher(&key).encrypt([[]; 0], name.as_bytes()).ok());
        encrypted.ok_or_else(broken)
    }

    pub(crate) fn decrypt_name(&self, encrypted: &[u8]) -> Option<String> {
        let key = self.for_names().ok()?;
        let name = without_traces(|| cipher(&key).decrypt([[]; 0], encrypted).ok())?;
        String::from_utf8(name).ok()
    }
}

fn cipher(key: &[u8; KEY_BYTES]) -> Aes128Siv {
    Aes128Siv::new(key.into())
}

/// What the disk shows instead of a name.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HiddenName {
    /// Leads back to the name.
    Complete(String),
    /// Only a digest, because the name is too long.
    Long(String),
}

/// What a name on the disk is.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FoundName {
    Encrypted(Vec<u8>),
    Long,
    Foreign,
}

impl FoundName {
    pub(crate) fn parse(name: &str) -> Self {
        match name.strip_prefix(LONG) {
            Some(_) => Self::Long,
            None => decode(name.as_bytes()).map_or(Self::Foreign, Self::Encrypted),
        }
    }
}

fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 8 / 5 + 1);
    let (mut waiting, mut bits) = (0_u32, 0);
    let mut push = |value: u32| {
        let index = usize::try_from(value % 32).unwrap_or_default();
        text.extend(LETTERS.get(index).map(|letter| char::from(*letter)));
    };
    for byte in bytes {
        waiting = waiting << 8 | u32::from(*byte);
        bits += 8;
        while bits >= BITS {
            bits -= BITS;
            push(waiting >> bits);
        }
        waiting &= (1 << bits) - 1;
    }
    if bits > 0 {
        push(waiting << (BITS - bits));
    }
    text
}

fn decode(text: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() * 5 / 8);
    let (mut waiting, mut bits) = (0_u32, 0);
    for letter in text {
        let value = match letter {
            b'a'..=b'z' => letter - b'a',
            b'2'..=b'7' => letter - b'2' + 26,
            _ => return None,
        };
        waiting = waiting << BITS | u32::from(value);
        bits += BITS;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from(waiting >> bits).ok()?);
            waiting &= (1 << bits) - 1;
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_again_and_belong_to_one_key() {
        let (key, other) = (ProfileKey::random().unwrap(), ProfileKey::random().unwrap());
        for name in ["History", "a", "Ä b.ldb", &"x".repeat(MAX_BYTES)] {
            let HiddenName::Complete(hidden) = key.hide_name(name).unwrap() else {
                panic!("{name} is not long");
            };
            assert!(hidden.len() <= 255);
            let FoundName::Encrypted(encrypted) = FoundName::parse(&hidden) else {
                panic!("{hidden} is a hidden name");
            };
            assert_eq!(key.decrypt_name(&encrypted).as_deref(), Some(name));
            assert_eq!(other.decrypt_name(&encrypted), None);
        }
        assert_eq!(FoundName::parse("History"), FoundName::Foreign);
    }

    #[test]
    fn long_names_become_short_ones() {
        let key = ProfileKey::random().unwrap();
        let hide = |end: &str| key.hide_name(&("x".repeat(MAX_BYTES) + end)).unwrap();
        let HiddenName::Long(hidden) = hide("a") else {
            panic!("the name is long");
        };
        assert!(hidden.len() < 60);
        assert_eq!(FoundName::parse(&hidden), FoundName::Long);
        assert_ne!(hide("b"), HiddenName::Long(hidden));
    }
}
