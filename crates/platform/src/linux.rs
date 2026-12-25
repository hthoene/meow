#[path = "linux/bus.rs"]
mod bus;
#[path = "linux/default_browser.rs"]
mod default_browser;
#[path = "linux/entries.rs"]
mod entries;
#[path = "linux/other_browsers.rs"]
mod other_browsers;
#[path = "linux/secret_service.rs"]
mod secret_service;

use std::{
    env,
    ffi::OsStr,
    fmt::Write,
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub(crate) use self::{
    default_browser::{choose_default_browser, is_default_browser},
    entries::{create_entry, has_entry, remove_entry},
    other_browsers::other_browsers,
    secret_service::{open_secret, protect_secret},
};
use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    Some(own_data_folder()?.join("meow"))
}

/// Where the programs of this user store their data.
fn own_data_folder() -> Option<PathBuf> {
    folder("XDG_DATA_HOME").or_else(|| Some(folder("HOME")?.join(".local/share")))
}

/// All folders with programs and their data. The one of the user comes first.
fn data_folders() -> impl Iterator<Item = PathBuf> {
    let shared = env::var_os("XDG_DATA_DIRS").filter(|folders| !folders.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let shared: Vec<_> = env::split_paths(&shared).collect();
    own_data_folder().into_iter().chain(shared)
}

/// Nothing to do: desktops notice new programs on their own.
pub(crate) fn announce_programs() {}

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

pub(crate) fn program_for(scheme: &str) -> Option<String> {
    let kind = format!("x-scheme-handler/{scheme}");
    let answer = command("xdg-mime", ["query", "default", &kind])
        .stdout(Stdio::piped())
        .output();
    let entry = String::from_utf8(answer.ok()?.stdout).ok()?;
    let entry = entry.trim();
    if entry.is_empty() {
        return None;
    }
    let content = data_folders()
        .find_map(|folder| fs::read_to_string(folder.join("applications").join(entry)).ok())?;
    let language = crate::language().unwrap_or_default();
    program_name(&content, &language).map(str::to_owned)
}

/// Reads the name from the description of a program, in the language of the user if there is one.
fn program_name<'a>(entry: &'a str, language: &str) -> Option<&'a str> {
    let language = language.split(['-', '_']).next().unwrap_or_default();
    let translated = format!("Name[{language}]");
    // Actions of the program follow in groups of their own, which have names as well.
    let mut lines = entry.lines().map(str::trim);
    lines.find(|line| *line == "[Desktop Entry]")?;
    let entries = lines.take_while(|line| !line.starts_with('['));
    let entries: Vec<_> = entries.filter_map(|line| line.split_once('=')).collect();
    let name = |key: &str| {
        let mut named = entries.iter().filter(|(known, _)| known.trim_end() == key);
        named.next().map(|(_, name)| name.trim_start())
    };
    name(&translated).or_else(|| name("Name"))
}

pub(crate) fn open_address(address: &str) -> bool {
    run("xdg-open", [address])
}

/// Returns whether the program ran and succeeded.
fn run(program: &str, arguments: impl IntoIterator<Item = impl AsRef<OsStr>>) -> bool {
    let status = command(program, arguments).stdout(Stdio::null()).status();
    status.is_ok_and(|status| status.success())
}

fn command(program: &str, arguments: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Command {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// An argument for the file of a program. The value is read twice: as a text of the file and then as an argument. Quotation marks are only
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

    #[test]
    fn the_desktop_starts_a_program_with_an_unusual_path() {
        assert_eq!(quoted("/opt/meow-1.0/meow"), "/opt/meow-1.0/meow");
        assert_eq!(quoted("/opt/a b/meow"), r#""/opt/a b/meow""#);
        assert_eq!(quoted(r"/a$b\c/100%/meow"), r#""/a\\$b\\\\c/100%%/meow""#);
    }

    #[test]
    fn programs_have_translated_names() {
        let entry =
            "[Desktop Entry]\nName=Mail\nName[de]=Post\nExec=x\n[Desktop Action a]\nName[fr]=Non\n";
        assert_eq!(program_name(entry, "de-DE"), Some("Post"));
        assert_eq!(program_name(entry, "fr-FR"), Some("Mail"));
        assert_eq!(program_name("Name=x", "en"), None);
    }
}
