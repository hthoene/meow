//! Windows stores parts of the memory of a program that crashes. They contain pages, passwords and keys,
//! so no such file may exist while a profile with a password is open.

use std::{
    env,
    ffi::{OsStr, OsString},
    fs, io,
    iter::once,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr,
};

use windows_sys::Win32::System::{
    Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter},
    ErrorReporting::WerAddExcludedApplication,
    Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
    Threading::{GetCurrentProcess, TerminateProcess},
};

use super::super::shared;

const LOOK_FURTHER: i32 = 0;
/// Where the settings for files about crashes are. Each program can have some of its own in there.
const SETTINGS: &str = r"SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps";
const LONGEST_PATH: usize = 1024;

/// Most crashes end up here before Windows reports them.
#[expect(unsafe_code, reason = "the standard library knows no exceptions")]
pub(super) fn end_without_report() {
    // SAFETY: The function lives as long as the program.
    unsafe { SetUnhandledExceptionFilter(Some(end)) };
}

#[expect(unsafe_code, reason = "called by Windows")]
unsafe extern "system" fn end(crash: *const EXCEPTION_POINTERS) -> i32 {
    if !shared::public().is_some_and(shared::Public::is_active) {
        return LOOK_FURTHER;
    }
    // SAFETY: Windows passes a description of the crash. The process ends here with its code.
    unsafe {
        let code = (*(*crash).ExceptionRecord).ExceptionCode;
        TerminateProcess(GetCurrentProcess(), code.cast_unsigned());
    }
    LOOK_FURTHER
}

/// Some crashes are reported at once, so Windows has to know that it must not do that for Meow. It
/// remembers this for the user.
#[expect(unsafe_code, reason = "the standard library knows no reports")]
pub(in crate::redirect) fn exclude_from_reports() -> io::Result<()> {
    let name = wide(&program_name()?);
    // SAFETY: The text ends with a zero.
    let result = unsafe { WerAddExcludedApplication(name.as_ptr(), 0) };
    if result < 0 {
        return Err(io::Error::from_raw_os_error(result));
    }
    Ok(())
}

/// A few crashes end the program without asking it, and Windows can be set up to store a file for each.
/// Removes those of Meow.
pub(in crate::redirect) fn remove_reports() -> io::Result<()> {
    let name = program_name()?;
    let own = Path::new(SETTINGS).join(&name);
    let folder = report_folder(own.as_os_str()).or_else(|| report_folder(SETTINGS.as_ref()));
    let usual = || Some(PathBuf::from(env::var_os("LOCALAPPDATA")?).join("CrashDumps"));
    let Some(folder) = folder.or_else(usual) else {
        return Ok(());
    };
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(cause) => return Err(cause),
    };
    // They are called `meow.exe.1234.dmp`.
    let start = [name.as_encoded_bytes(), b"."].concat();
    for entry in entries {
        let entry = entry?;
        if entry.file_name().as_encoded_bytes().starts_with(&start) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

#[expect(
    unsafe_code,
    reason = "the standard library does not read the registry"
)]
fn report_folder(settings: &OsStr) -> Option<PathBuf> {
    let (settings, value) = (wide(settings), wide("DumpFolder".as_ref()));
    let mut folder = [0_u16; LONGEST_PATH];
    let mut bytes = u32::try_from(size_of_val(&folder)).ok()?;
    // SAFETY: The texts end with a zero, and the size is the one of the buffer.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            settings.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            folder.as_mut_ptr().cast(),
            &raw mut bytes,
        )
    };
    let text = folder.split(|unit| *unit == 0).next()?;
    (result == 0).then(|| OsString::from_wide(text).into())
}

fn program_name() -> io::Result<OsString> {
    let program = env::current_exe()?;
    let name = program.file_name().ok_or(io::ErrorKind::InvalidFilename)?;
    Ok(name.to_owned())
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(once(0)).collect()
}
