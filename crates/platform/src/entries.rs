//! Programs of the user that Meow adds to the system.
//!
//! The title comes from a website. Everything that the system could read as more than a text is replaced
//! or escaped, and it never becomes part of a command.

use std::{fmt, fs, io, path::Path};

use crate::system;

/// What the system shows and starts. `Debug` hides which website it is.
pub struct Entry<'a> {
    /// Consists of letters, digits and hyphens. Windows of the program have it as well.
    pub system_name: &'a str,
    /// One line without control characters.
    pub title: &'a str,
    pub description: &'a str,
    /// An absolute path.
    pub program: &'a Path,
    /// Not escaped, so they must not come from others.
    pub arguments: &'a [String],
    /// PNG files, the largest one first. Without any, the entry keeps the icon that it had before.
    pub icons: &'a [EntryIcon<'a>],
    /// Exists and belongs to this entry alone.
    pub folder: &'a Path,
    /// Tells this installation of Meow apart from earlier ones, which may have taken their entries along.
    pub installation: &'a str,
}

impl fmt::Debug for Entry<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Entry")
            .field("system_name", &self.system_name)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EntryIcon<'a> {
    pub width_pixels: u32,
    pub height_pixels: u32,
    pub png: &'a [u8],
}

/// In the folder of the entry.
const INSTALLATION: &str = "installation";

/// Adds a program for this user. Waits for the disk, so it needs a thread of its own.
pub fn create_entry(entry: &Entry<'_>) -> io::Result<()> {
    system::create_entry(entry)?;
    // Written last, because it tells that the rest is complete.
    fs::write(entry.folder.join(INSTALLATION), entry.installation)
}

/// Adds a program again that disappeared together with an earlier installation of Meow. One that this
/// installation has added was removed by the user and stays away. Waits for the disk as well.
pub fn restore_entry(entry: &Entry<'_>) -> io::Result<()> {
    let creator = fs::read_to_string(entry.folder.join(INSTALLATION));
    let is_known = creator.is_ok_and(|creator| creator == entry.installation);
    if is_known || system::has_entry(entry.system_name, entry.folder) {
        return Ok(());
    }
    create_entry(entry)
}

/// Removes what [`create_entry`] added outside of `folder`. Succeeds if it is already gone.
pub fn remove_entry(system_name: &str, folder: &Path) -> io::Result<()> {
    match system::remove_entry(system_name, folder) {
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// For systems that show the name of a file. There, the entry remembers it in its folder.
#[cfg(any(not(target_os = "linux"), test))]
pub(crate) mod named {
    use std::{
        fs, io,
        path::{Path, PathBuf},
    };

    /// In the folder of the entry.
    const NAME: &str = "name";
    /// Windows takes these for devices, whatever follows behind a dot.
    const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];
    const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];

    /// A path in `menu` that is still free, which is remembered in the folder of the entry.
    pub(crate) fn reserve(
        menu: &Path,
        title: &str,
        extension: &str,
        folder: &Path,
    ) -> io::Result<PathBuf> {
        let title = file_name(title);
        let names = (1..100).map(|number| match number {
            1 => format!("{title}.{extension}"),
            _ => format!("{title} ({number}).{extension}"),
        });
        let mut free = names.filter(|name| !menu.join(name).exists());
        let name = free.next().ok_or(io::ErrorKind::AlreadyExists)?;
        fs::create_dir_all(menu)?;
        fs::write(folder.join(NAME), &name)?;
        Ok(menu.join(name))
    }

    /// Where the entry with this folder was put in `menu`. If the user removed it, another one may be there.
    pub(crate) fn find(menu: &Path, folder: &Path) -> io::Result<PathBuf> {
        let name = fs::read_to_string(folder.join(NAME))?;
        // Nothing else may be removed, whatever is in the file.
        let is_name = Path::new(&name)
            .file_name()
            .is_some_and(|own| own == &*name);
        let path = menu.join(&name);
        is_name
            .then_some(path)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    fn file_name(title: &str) -> String {
        let is_usable =
            |character: char| !character.is_control() && !r#"<>:"/\|?*"#.contains(character);
        let usable: String = title
            .chars()
            .map(|character| if is_usable(character) { character } else { ' ' })
            .collect();
        let words: Vec<_> = usable.split_whitespace().collect();
        // Windows drops dots at the end, and macOS hides names that begin with one.
        let name = words.join(" ").trim_matches(['.', ' ']).to_owned();
        if name.is_empty() || is_device(&name) {
            format!("App {name}").trim_end().to_owned()
        } else {
            name
        }
    }

    fn is_device(name: &str) -> bool {
        let stem = name.split('.').next().unwrap_or_default();
        let stem = stem.trim_end().to_lowercase();
        let number = |device: &&str| stem.strip_prefix(device).map(|rest| rest.chars().count());
        DEVICES.contains(&&*stem)
            || NUMBERED_DEVICES
                .iter()
                .any(|device| number(device) == Some(1))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_title_becomes_the_name_of_one_file() {
            for (title, expected) in [
                ("Railguide", "Railguide"),
                (r"..\..\Startup\a: b", "Startup a b"),
                ("../../.bashrc", "bashrc"),
                ("a\nb", "a b"),
                ("con.example", "App con.example"),
                ("COM1", "App COM1"),
                ("Company", "Company"),
                ("...", "App"),
            ] {
                assert_eq!(file_name(title), expected);
            }
        }

        #[test]
        fn entries_with_the_same_title_do_not_replace_each_other() {
            let home = tempfile::tempdir().unwrap();
            let menu = home.path().join("menu");
            let folders = ["a", "b"].map(|name| home.path().join(name));
            for (folder, expected) in folders.iter().zip(["Mail.lnk", "Mail (2).lnk"]) {
                fs::create_dir(folder).unwrap();
                let path = reserve(&menu, "Mail", "lnk", folder).unwrap();
                assert_eq!(path, menu.join(expected));
                fs::write(&path, "").unwrap();
                assert_eq!(find(&menu, folder).unwrap(), path);
            }
            fs::write(folders[0].join(NAME), "../b").unwrap();
            assert!(find(&menu, &folders[0]).is_err());
        }
    }
}
