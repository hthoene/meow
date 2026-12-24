//! Shortcuts in the start menu, and which program a window belongs to.

use std::{
    ffi::{OsString, c_void},
    fs, io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::HWND,
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::Com::{
            CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile,
            StructuredStorage::PROPVARIANT,
        },
        UI::Shell::{
            FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT,
            PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            SHGetKnownFolderPath, ShellLink,
        },
    },
    core::{HSTRING, Interface, Result},
};

use super::with_com;
use crate::entries::{Entry, EntryIcon, named};

/// The uninstaller removes this folder, see `packaging/windows/meow.iss`.
const MENU: &str = "Meow Apps";
const ICON: &str = "icon.ico";

pub(crate) fn create_entry(entry: &Entry<'_>) -> io::Result<()> {
    if !entry.icons.is_empty() {
        fs::write(entry.folder.join(ICON), icon_file(entry.icons))?;
    }
    let shortcut = named::reserve(&menu()?, entry.title, "lnk", entry.folder)?;
    with_com(|| write_shortcut(entry, &shortcut)).map_err(io::Error::from)
}

pub(crate) fn has_entry(system_name: &str, folder: &Path) -> bool {
    menu().is_ok_and(|menu| find(&menu, system_name, folder).is_ok())
}

/// Fails if the shortcut there belongs to another program.
fn find(menu: &Path, system_name: &str, folder: &Path) -> io::Result<PathBuf> {
    let shortcut = named::find(menu, folder)?;
    let name = system_name.encode_utf16().flat_map(u16::to_le_bytes);
    let name: Vec<_> = name.collect();
    let content = fs::read(&shortcut)?;
    let is_own = content.windows(name.len()).any(|part| part == name);
    is_own
        .then_some(shortcut)
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}

pub(crate) fn remove_entry(system_name: &str, folder: &Path) -> io::Result<()> {
    let menu = menu()?;
    fs::remove_file(find(&menu, system_name, folder)?)?;
    // Fails as long as there are others.
    let _ = fs::remove_dir(menu);
    Ok(())
}

/// The folder of this user, who may have moved it.
#[expect(unsafe_code, reason = "only the system knows where it is")]
fn menu() -> io::Result<PathBuf> {
    // SAFETY: The identifier lives as long as the program.
    let programs = unsafe { SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None) }?;
    // SAFETY: A successful call returns a text that ends with a zero.
    let path = OsString::from_wide(unsafe { programs.as_wide() });
    // SAFETY: The system expects this, and the text is not used any more.
    unsafe { CoTaskMemFree(Some(programs.as_ptr().cast())) };
    Ok(PathBuf::from(path).join(MENU))
}

#[expect(unsafe_code, reason = "only COM writes shortcuts")]
fn write_shortcut(entry: &Entry<'_>, path: &Path) -> Result<()> {
    let arguments = entry.arguments.join(" ");
    // SAFETY: COM is ready on this thread, and all texts live until their calls return.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(entry.program))?;
        link.SetArguments(&HSTRING::from(arguments))?;
        link.SetDescription(&HSTRING::from(entry.description))?;
        let icon = entry.folder.join(ICON);
        if icon.exists() {
            link.SetIconLocation(&HSTRING::from(icon.as_path()), 0)?;
        }
        set_program(&link.cast()?, entry.system_name)?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(path), true)
    }
}

#[expect(unsafe_code, reason = "only COM knows properties")]
fn set_program(properties: &IPropertyStore, system_name: &str) -> Result<()> {
    let name = PROPVARIANT::from(system_name);
    // SAFETY: Both arguments live until the call returns.
    unsafe {
        properties.SetValue(&PKEY_AppUserModel_ID, &raw const name)?;
        properties.Commit()
    }
}

#[expect(unsafe_code, reason = "only COM knows the properties of windows")]
pub(crate) fn identify_window(window: *mut c_void, system_name: &str) -> bool {
    // SAFETY: The caller vouches for the window, and the system refuses unknown ones.
    let properties = unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(HWND(window)) };
    properties.is_ok_and(|properties| set_program(&properties, system_name).is_ok())
}

/// Windows chooses the best size out of one file.
fn icon_file(icons: &[EntryIcon<'_>]) -> Vec<u8> {
    const HEADER_BYTES: usize = 6;
    const ENTRY_BYTES: usize = 16;
    // 0 stands for 256.
    let side = |pixels: u32| u8::try_from(pixels).unwrap_or(0);
    let number = |length: usize| u32::try_from(length).unwrap_or_default();
    let count = u16::try_from(icons.len()).unwrap_or_default();
    let mut file: Vec<u8> = [0, 1, count]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut start = HEADER_BYTES + icons.len() * ENTRY_BYTES;
    for icon in icons {
        file.extend([side(icon.width_pixels), side(icon.height_pixels), 0, 0]);
        // One plane with 32 bits for each pixel.
        file.extend([1_u16, 32].into_iter().flat_map(u16::to_le_bytes));
        file.extend(
            [number(icon.png.len()), number(start)]
                .into_iter()
                .flat_map(u32::to_le_bytes),
        );
        start += icon.png.len();
    }
    file.extend(icons.iter().flat_map(|icon| icon.png));
    file
}
