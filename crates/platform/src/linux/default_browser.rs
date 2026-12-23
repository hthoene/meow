//! Makes Meow the browser of the desktop.

use std::{fs, io, path::Path};

use super::{command, data_folders, own_data_folder, run};

/// How the desktop calls Meow. A package brings a file with this name.
const ENTRY: &str = "meow.desktop";
const SETTING: &str = "default-web-browser";

#[expect(
    clippy::unnecessary_wraps,
    reason = "other systems cannot always offer Meow"
)]
pub(crate) fn is_default_browser() -> Option<bool> {
    let answer = command("xdg-settings", ["check", SETTING, ENTRY]).output();
    Some(answer.is_ok_and(|answer| answer.stdout.trim_ascii() == b"yes"))
}

pub(crate) fn choose_default_browser(program: &Path, icon: &[u8]) -> bool {
    let Some(own) = own_data_folder() else {
        return false;
    };
    let is_packaged = data_folders()
        .filter(|folder| *folder != own)
        .any(|folder| folder.join("applications").join(ENTRY).exists());
    let is_known = is_packaged || add(&own, program, icon).is_ok();
    is_known && run("xdg-settings", ["set", SETTING, ENTRY])
}

/// Adds Meow to the programs of this user.
fn add(data: &Path, program: &Path, icon: &[u8]) -> io::Result<()> {
    let icons = data.join("icons/hicolor/128x128/apps");
    fs::create_dir_all(&icons)?;
    fs::write(icons.join("meow.png"), icon)?;
    let programs = data.join("applications");
    fs::create_dir_all(&programs)?;
    let program = program.to_str().ok_or(io::ErrorKind::InvalidFilename)?;
    fs::write(programs.join(ENTRY), entry(program))?;
    // Not every desktop has this list, and those without it read the files themselves.
    let _is_listed = run("update-desktop-database", [&programs]);
    Ok(())
}

fn entry(program: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Meow\n\
         GenericName=Web Browser\n\
         GenericName[de]=Webbrowser\n\
         Exec={} %U\n\
         Icon=meow\n\
         Terminal=false\n\
         Categories=Network;WebBrowser;\n\
         MimeType=text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;\n",
        quoted(program)
    )
}

/// The value is read twice: as a text of the file and then as an argument. Quotation marks are only
/// there when needed, because `xdg-settings` does not find a program within them.
fn quoted(program: &str) -> String {
    let is_plain = |character: char| character.is_alphanumeric() || "/._-+@:,=".contains(character);
    if program.chars().all(is_plain) {
        return program.to_owned();
    }
    let mut quoted = "\"".to_owned();
    for character in program.chars() {
        match character {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str(r"\\");
                quoted.push(character);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_starts_a_program_with_an_unusual_path() {
        assert_eq!(quoted("/opt/meow-1.0/meow"), "/opt/meow-1.0/meow");
        assert_eq!(quoted("/opt/a b/meow"), r#""/opt/a b/meow""#);
        assert_eq!(quoted(r"/a$b\c/100%/meow"), r#""/a\\$b\\\\c/100%%/meow""#);
    }
}
