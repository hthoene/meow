use std::{
    ffi::OsStr,
    fmt::Write,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    let data = folder("XDG_DATA_HOME").or_else(|| Some(folder("HOME")?.join(".local/share")))?;
    Some(data.join("meow"))
}

/// There is only one way to write a path.
pub(crate) fn usual_path(path: PathBuf) -> PathBuf {
    path
}

/// Nothing to do: the system recognises programs by other means.
pub(crate) fn identify() -> bool {
    true
}

/// Chrome brings its own allocator. CEF is built without it on Linux and uses the one of glibc, which
/// keeps up to eight arenas per processor and raises its thresholds with the size of what a page
/// frees. Pages then hold on to memory long after they loaded. Fixed values stop that. The processes
/// for pages are copies of one that started here, so they inherit them.
#[expect(
    unsafe_code,
    reason = "the standard library does not configure the allocator"
)]
pub(crate) fn return_unused_memory() -> bool {
    const ARENAS: libc::c_int = 2;
    const THRESHOLD_BYTES: libc::c_int = 128 * 1024;
    [
        (libc::M_ARENA_MAX, ARENAS),
        (libc::M_TRIM_THRESHOLD, THRESHOLD_BYTES),
        (libc::M_MMAP_THRESHOLD, THRESHOLD_BYTES),
    ]
    .into_iter()
    // SAFETY: The call takes no pointers, and no other thread uses the allocator yet.
    .all(|(parameter, value)| unsafe { libc::mallopt(parameter, value) == 1 })
}

/// Nothing to do: only Windows asks for this.
pub(crate) fn give_up_foreground() -> bool {
    true
}

#[expect(unsafe_code, reason = "the standard library cannot change priorities")]
pub(crate) fn enter_background() -> bool {
    const LOWEST: libc::c_int = 19;
    // SAFETY: The call takes no pointers. On Linux, 0 stands for the calling thread only.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, LOWEST) == 0 }
}

pub(crate) fn open_file(file: &Path) -> bool {
    run("xdg-open", [file])
}

/// Only file managers with this interface can select a file. The others open the folder.
pub(crate) fn reveal_file(file: &Path) -> bool {
    let files = format!("array:string:{}", address(file));
    let shown = run(
        "dbus-send",
        [
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.FileManager1",
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1.ShowItems",
            &files,
            "string:",
        ],
    );
    shown || file.parent().is_some_and(open_file)
}

/// Returns whether the program ran and succeeded.
fn run(program: &str, arguments: impl IntoIterator<Item = impl AsRef<OsStr>>) -> bool {
    let mut command = Command::new(program);
    command.args(arguments).stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command.status().is_ok_and(|status| status.success())
}

/// Without commas, because they separate the files.
fn address(file: &Path) -> String {
    let mut address = "file://".to_owned();
    for byte in file.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            address.push(char::from(*byte));
        } else {
            // Writing into a text cannot fail.
            let _ = write!(address, "%{byte:02X}");
        }
    }
    address
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_cannot_add_other_files() {
        let file = Path::new("/home/a b,c/\u{fc}.pdf");
        assert_eq!(address(file), "file:///home/a%20b%2Cc/%C3%BC.pdf");
    }
}
