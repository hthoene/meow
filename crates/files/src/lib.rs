//! Reads and writes the files of a profile, which are encrypted if the user protects it with a password.
//!
//! ```text
//! profiles/profile-<id>/          a profile without a password, readable
//! protected/profile-<id>/key      the key of a protected one, encrypted with its password
//! protected/profile-<id>/data/    its files, each one encrypted, with encrypted names
//! protected/profile-<id>/names/   encrypted names that are too long for the disk
//! profiles/profile-<id>           an empty file in the place of its folder
//! ```
//!
//! Chromium knows every profile under its first path. For a protected one, `engine-cef` leads each
//! call to the encrypted files. The empty file makes sure that a call that was missed fails instead of
//! leaving something readable.
//!
//! A file starts with a random identifier that leads to its own key. Its content follows in blocks,
//! each encrypted with AES-256-GCM. Whoever has the disk can still see how many files there are, how
//! large they are and when they changed.

mod block;
mod content;
mod convert;
mod files;
mod hidden;
mod key;
mod name;
mod password;
mod protected;
mod read_ahead;
mod sealed;

pub use block::{HEADER_BYTES, HeaderStart, header_start, physical_size, visible_size};
pub use content::{Content, RawFile};
pub use convert::Progress;
pub use files::{Encryption, Entry, Files};
pub use hidden::HiddenFolder;
pub use key::{FileId, FileKey, HandedOver, ProfileKey, SecretKey};
pub use password::PasswordError;
pub use protected::ProtectedFolder;
pub use sealed::Sealer;
