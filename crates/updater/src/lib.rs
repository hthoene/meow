//! Installs new versions of Meow next to the running one and switches between them.
//!
//! An installation looks like this, everywhere and without administrator rights:
//!
//! ```text
//! meow(.exe)              launcher, the only fixed path
//! state.json              which version to start and which one to return to
//! versions/<version>/     one complete version each, with its engine and `files.json`
//! downloads/              unfinished downloads
//! ```
//!
//! [`Updater`] assembles a new version in its own folder while Meow runs. Nothing changes for the
//! running version until [`launch`] switches over at the next start. If the new version does not
//! confirm that it works, the launcher returns to the one before.

mod digest;
mod download;
mod error;
mod files;
#[cfg(feature = "http")]
mod http;
mod installation;
mod launch;
#[cfg_attr(windows, path = "registration/windows.rs")]
#[cfg_attr(not(windows), path = "registration/elsewhere.rs")]
mod registration;
mod release;
mod requests;
mod stage;
mod state;
mod transport;
mod updater;

pub use digest::Digest;
pub use error::Error;
#[cfg(feature = "http")]
pub use http::HttpTransport;
pub use installation::{Installation, InstalledFiles, Running};
pub use launch::{launch, run_launcher};
pub use release::{Download, Patch, Release, ReleaseFile, SignedRelease, TrustedKeys};
pub use semver::Version;
pub use transport::{Body, Transport};
pub use updater::{Command, Event, Mode, Settings, Updater};
