//! Keeps Chromium from writing down the tabs of its windows.
//!
//! Chromium would restore them after a crash, but Meow does that itself. The list also names closed
//! tabs, and there is no way to remove one from it.

use std::io;

use meow_files::Files;

const FOLDER: &str = "Sessions";

/// Puts an empty file in the place of the folder before the profile opens, so Chromium cannot write
/// there.
pub(crate) fn prevent(profile: &Files) -> io::Result<()> {
    match profile.metadata(FOLDER) {
        Ok(existing) if existing.is_file() => return Ok(()),
        Ok(_) => profile.remove_folder(FOLDER)?,
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => {}
        Err(cause) => return Err(cause),
    }
    profile.write(FOLDER, b"")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn former_sessions_go_away_and_no_new_ones_begin() {
        let folder = tempfile::tempdir().unwrap();
        let profile = Files::readable(folder.path().to_owned());
        let session = Path::new(FOLDER).join("Session_134");
        profile.create_folder(FOLDER).unwrap();
        profile.write(&session, b"https://a.example/").unwrap();
        for _ in 0..2 {
            prevent(&profile).unwrap();
            assert!(profile.create_folder(FOLDER).is_err());
            assert!(profile.write(&session, b"").is_err());
        }
    }
}
