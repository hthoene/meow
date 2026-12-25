//! Lets the data protection of Windows encrypt secrets with a key that belongs to the user.

use std::{
    io,
    ptr::{null, null_mut},
    slice,
};

use windows_sys::Win32::{
    Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_INVALID_DATA, ERROR_INVALID_PARAMETER, ERROR_PATH_NOT_FOUND,
        LocalFree, NTE_BAD_KEY_STATE,
    },
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use zeroize::{Zeroize, Zeroizing};

use crate::secret::{OpenedSecret, ProtectedSecret, Protection, SecretError, kind};

pub(crate) fn protect_secret(secret: &[u8]) -> Result<ProtectedSecret, SecretError> {
    let encrypted = convert(secret, true).map_err(SecretError::Unavailable)?;
    Ok(ProtectedSecret {
        bytes: [&[kind::WINDOWS], &**encrypted].concat(),
        protection: Protection::System,
    })
}

pub(crate) fn open_secret(protected: &[u8]) -> Result<OpenedSecret, SecretError> {
    let encrypted = match protected.split_first() {
        Some((&kind::WINDOWS, encrypted)) => encrypted,
        Some((&(kind::STORED_KEY | kind::FIXED_KEY), _)) => return Err(SecretError::Lost),
        _ => return Err(SecretError::Damaged),
    };
    Ok(OpenedSecret {
        secret: convert(encrypted, false).map_err(why_closed)?,
        protection: Protection::System,
    })
}

/// Encrypts or decrypts, without ever asking the user.
#[expect(unsafe_code, reason = "the standard library knows no data protection")]
fn convert(bytes: &[u8], encrypt: bool) -> io::Result<Zeroizing<Vec<u8>>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len()).map_err(|_| io::ErrorKind::InvalidInput)?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let silent = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: `input` describes `bytes`, which both calls only read, and `output` can be written. All
    // other pointers may be null.
    let converted = unsafe {
        if encrypt {
            let (name, more) = (null(), null());
            CryptProtectData(
                &raw const input,
                name,
                more,
                null(),
                null(),
                silent,
                &raw mut output,
            )
        } else {
            let name = null_mut();
            CryptUnprotectData(
                &raw const input,
                name,
                null(),
                null(),
                null(),
                silent,
                &raw mut output,
            )
        }
    };
    if converted == 0 {
        return Err(io::Error::last_os_error());
    }
    if output.pbData.is_null() {
        return Ok(Zeroizing::default());
    }
    let length = usize::try_from(output.cbData).map_err(io::Error::other)?;
    // SAFETY: The call succeeded, so this many bytes are there. They belong to this function alone.
    let result = unsafe { slice::from_raw_parts_mut(output.pbData, length) };
    let copy = Zeroizing::new(result.to_vec());
    result.zeroize();
    // SAFETY: The system asks for this, and nothing uses the memory from here on.
    unsafe { LocalFree(output.pbData.cast()) };
    Ok(copy)
}

fn why_closed(error: io::Error) -> SecretError {
    let code = error.raw_os_error().unwrap_or_default();
    match (code, u32::try_from(code)) {
        (NTE_BAD_KEY_STATE, _) | (_, Ok(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND)) => {
            SecretError::Lost
        }
        (_, Ok(ERROR_INVALID_DATA | ERROR_INVALID_PARAMETER)) => SecretError::Damaged,
        _ => SecretError::Unavailable(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_opens_again() {
        for secret in [&b"secret"[..], b""] {
            let protected = protect_secret(secret).unwrap();
            assert_eq!(protected.protection, Protection::System);
            assert_eq!(*open_secret(&protected.bytes).unwrap().secret, secret);
        }
    }

    #[test]
    fn changed_and_cut_secrets_are_damaged() {
        let bytes = protect_secret(b"secret").unwrap().bytes;
        let mut changed = bytes.clone();
        *changed.last_mut().unwrap() ^= 1;
        for damaged in [&*changed, &bytes[..bytes.len() - 1], &bytes[..1]] {
            let opened = open_secret(damaged);
            assert!(matches!(opened, Err(SecretError::Damaged)), "{opened:?}");
        }
    }
}
