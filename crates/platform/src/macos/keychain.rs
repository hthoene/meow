//! Keeps the key for the secrets of Meow in the keychain of the user.

use std::io;

use core_foundation::data::CFData;
use security_framework::{
    base::Error,
    item::{ItemAddOptions, ItemAddValue, ItemClass},
    passwords::{PasswordOptions, generic_password},
};
use zeroize::Zeroizing;

use crate::secret::{
    OpenedSecret, ProtectedSecret, SecretError,
    wrapping::{self, FoundKeys, Key, KeyStore},
};

/// The user sees it in the keychain, and in the question whether Meow may use it.
const SERVICE: &str = "Meow Safe Storage";
const ACCOUNT: &str = "Meow";
const DUPLICATE_ITEM: i32 = -25299;
const ITEM_NOT_FOUND: i32 = -25300;

pub(crate) fn protect_secret(secret: &[u8]) -> Result<ProtectedSecret, SecretError> {
    wrapping::protect(|| Ok(Keychain), secret)
}

pub(crate) fn open_secret(protected: &[u8]) -> Result<OpenedSecret, SecretError> {
    wrapping::open(|| Ok(Keychain), protected)
}

struct Keychain;

impl KeyStore for Keychain {
    fn keys(&mut self) -> Result<FoundKeys, SecretError> {
        let options = PasswordOptions::new_generic_password(SERVICE, ACCOUNT);
        let keys = match generic_password(options).map(Zeroizing::new) {
            Ok(bytes) => Key::new(&bytes).into_iter().collect(),
            Err(error) if error.code() == ITEM_NOT_FOUND => Vec::new(),
            Err(error) => return Err(unavailable(error)),
        };
        let complete = true;
        Ok(FoundKeys { keys, complete })
    }

    fn add(&mut self, key: &Key) -> Result<(), SecretError> {
        let mut item = ItemAddOptions::new(ItemAddValue::Data {
            class: ItemClass::generic_password(),
            data: CFData::from_buffer(key.reveal()),
        });
        item.set_service(SERVICE).set_account_name(ACCOUNT);
        match item.set_label(SERVICE).add() {
            // Another Meow was faster.
            Err(error) if error.code() == DUPLICATE_ITEM => Ok(()),
            added => added.map_err(unavailable),
        }
    }
}

fn unavailable(error: Error) -> SecretError {
    SecretError::Unavailable(io::Error::other(error))
}
