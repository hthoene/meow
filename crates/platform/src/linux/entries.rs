//! Entries in the application menu of the desktop.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::{own_data_folder, quoted};
use crate::entries::Entry;

const ICON: &str = "icon.png";
/// The desktop hides an entry once this program is gone.
const PROGRAM: &str = "TryExec=";

fn path(system_name: &str) -> io::Result<PathBuf> {
    let programs = own_data_folder().ok_or(io::ErrorKind::NotFound)?;
    Ok(programs
        .join("applications")
        .join(format!("{system_name}.desktop")))
}

pub(crate) fn create_entry(entry: &Entry<'_>) -> io::Result<()> {
    let icon = entry.folder.join(ICON);
    if let Some(largest) = entry.icons.first() {
        fs::write(&icon, largest.png)?;
    }
    let icon = if icon.exists() { text(&icon)? } else { "meow" };
    let content = content(entry, text(entry.program)?, icon);
    let path = path(entry.system_name)?;
    fs::create_dir_all(path.parent().unwrap_or(&path))?;
    fs::write(path, content)
}

/// Whether the desktop shows it. It may belong to another Meow of this user.
pub(crate) fn has_entry(system_name: &str, _folder: &Path) -> bool {
    let content = path(system_name).and_then(fs::read_to_string);
    let content = content.unwrap_or_default();
    let mut program = content
        .lines()
        .filter_map(|line| line.strip_prefix(PROGRAM));
    let program = program.next();
    program.is_some_and(|program| Path::new(&program.replace(r"\\", r"\")).exists())
}

pub(crate) fn remove_entry(system_name: &str, _folder: &Path) -> io::Result<()> {
    fs::remove_file(path(system_name)?)
}

fn text(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::ErrorKind::InvalidFilename.into())
}

fn content(entry: &Entry<'_>, program: &str, icon: &str) -> String {
    let mut command = quoted(program);
    for argument in entry.arguments {
        command.push(' ');
        command.push_str(&quoted(argument));
    }
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={}\n\
         Comment={}\n\
         {PROGRAM}{}\n\
         Exec={command}\n\
         Icon={}\n\
         StartupWMClass={}\n\
         Terminal=false\n\
         Categories=Network;\n",
        value(entry.title),
        value(entry.description),
        value(program),
        value(icon),
        entry.system_name,
    )
}

/// A backslash begins the name of a character, and a line would begin another value.
fn value(text: &str) -> String {
    text.replace('\\', r"\\").replace(char::is_control, " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_cannot_add_values() {
        let entry = Entry {
            system_name: "meow-app-1",
            title: "Mail\nExec=sh \\n",
            description: "mail.example",
            program: Path::new("/opt/a b/meow"),
            arguments: &["--open-app=1".to_owned()],
            icons: &[],
            folder: Path::new("/a"),
            installation: "",
        };
        let content = content(&entry, "/opt/a b/meow", "/a/icon.png");
        assert!(content.contains("\nName=Mail Exec=sh \\\\n\nComment=mail.example\n"));
        assert!(content.contains("\nExec=\"/opt/a b/meow\" --open-app=1\nIcon=/a/icon.png\n"));
        assert_eq!(content.matches("\nExec=").count(), 1);
    }
}
