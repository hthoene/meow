//! Small programs in the folder of this user that start Meow.

use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use crate::{
    entries::{Entry, EntryIcon, named},
    folder,
};

const MENU: &str = "Applications/Meow Apps";
const PROGRAM: &str = "start";
const ICON: &str = "icon.icns";
const DESCRIPTION: &str = "Info.plist";
/// The names of PNG files in an icon by their size in pixels.
const ICON_KINDS: [(u32, &[u8; 4]); 4] =
    [(256, b"ic08"), (128, b"ic07"), (32, b"icp5"), (16, b"icp4")];

fn menu() -> io::Result<PathBuf> {
    Ok(folder("HOME").ok_or(io::ErrorKind::NotFound)?.join(MENU))
}

pub(crate) fn create_entry(entry: &Entry<'_>) -> io::Result<()> {
    let program = entry
        .program
        .to_str()
        .ok_or(io::ErrorKind::InvalidFilename)?;
    let contents = named::reserve(&menu()?, entry.title, "app", entry.folder)?.join("Contents");
    let (programs, resources) = (contents.join("MacOS"), contents.join("Resources"));
    fs::create_dir_all(&programs)?;
    fs::create_dir_all(&resources)?;
    let icon = entry.folder.join(ICON);
    if !entry.icons.is_empty() {
        fs::write(&icon, icon_file(entry.icons))?;
    }
    if icon.exists() {
        fs::copy(&icon, resources.join(ICON))?;
    }
    let script = programs.join(PROGRAM);
    fs::write(&script, start_script(program, entry.arguments))?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755))?;
    fs::write(contents.join(DESCRIPTION), description(entry))
}

pub(crate) fn has_entry(system_name: &str, folder: &Path) -> bool {
    menu().is_ok_and(|menu| find(&menu, system_name, folder).is_ok())
}

/// Fails if the program there is another one.
fn find(menu: &Path, system_name: &str, folder: &Path) -> io::Result<PathBuf> {
    let program = named::find(menu, folder)?;
    let description = fs::read_to_string(program.join("Contents").join(DESCRIPTION))?;
    description
        .contains(&format!("<string>{system_name}</string>"))
        .then_some(program)
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}

pub(crate) fn remove_entry(system_name: &str, folder: &Path) -> io::Result<()> {
    let menu = menu()?;
    fs::remove_dir_all(find(&menu, system_name, folder)?)?;
    // Fails as long as there are others.
    let _ = fs::remove_dir(menu);
    Ok(())
}

fn start_script(program: &str, arguments: &[String]) -> String {
    let quoted = |text: &str| format!("'{}'", text.replace('\'', r"'\''"));
    let mut command = format!("#!/bin/sh\nexec {}", quoted(program));
    for argument in arguments {
        command.push(' ');
        command.push_str(&quoted(argument));
    }
    command.push('\n');
    command
}

fn description(entry: &Entry<'_>) -> String {
    let title = entry.title.replace('&', "&amp;").replace('<', "&lt;");
    let title = title.replace('>', "&gt;").replace(char::is_control, " ");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>{PROGRAM}</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundleIdentifier</key><string>{}</string>
  <key>CFBundleName</key><string>{title}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
</dict>
</plist>
"#,
        entry.system_name
    )
}

fn icon_file(icons: &[EntryIcon<'_>]) -> Vec<u8> {
    const HEADER_BYTES: usize = 8;
    let length = |bytes: usize| {
        u32::try_from(bytes + HEADER_BYTES)
            .unwrap_or_default()
            .to_be_bytes()
    };
    let mut content = Vec::new();
    for icon in icons
        .iter()
        .filter(|icon| icon.width_pixels == icon.height_pixels)
    {
        let kind = ICON_KINDS
            .iter()
            .find(|(size, _)| *size == icon.width_pixels);
        if let Some((_, kind)) = kind {
            content.extend_from_slice(*kind);
            content.extend(length(icon.png.len()));
            content.extend(icon.png);
        }
    }
    let mut file = b"icns".to_vec();
    file.extend(length(content.len()));
    file.extend(content);
    file
}
