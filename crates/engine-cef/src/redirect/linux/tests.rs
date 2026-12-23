//! Calls the replaced functions the way Chromium does.

use std::{
    ffi::{CStr, CString, c_int, c_long, c_void},
    fs, mem,
    os::unix::ffi::OsStrExt,
    path::Path,
};

use super::{all_replacements, create_shared, descriptors::confirm_close};
use crate::redirect::shared;

const CONTENT: &[u8] = b"content of a page";

/// The function that Chromium gets for a name.
fn ours<T: Copy>(name: &CStr) -> T {
    let all = all_replacements();
    let (_, function) = all.iter().find(|(known, _)| *known == name).unwrap();
    assert_eq!(size_of::<T>(), size_of_val(function));
    // SAFETY: The tests name the type of the function.
    unsafe { mem::transmute_copy(function) }
}

fn text(path: &Path) -> CString {
    CString::new(path.as_os_str().as_bytes()).unwrap()
}

fn open_at(folder: c_int, path: &CStr, flags: c_int) -> c_int {
    type Open = unsafe extern "C" fn(c_int, *const i8, c_int, u32) -> c_int;
    // SAFETY: The path is valid.
    unsafe { ours::<Open>(c"openat64")(folder, path.as_ptr(), flags, 0o600) }
}

fn open(path: &Path, flags: c_int) -> c_int {
    open_at(libc::AT_FDCWD, &text(path), flags)
}

fn close(descriptor: c_int) {
    assert_eq!(
        ours::<extern "C" fn(c_int) -> c_int>(c"close")(descriptor),
        0
    );
}

fn write(descriptor: c_int, bytes: &[u8]) {
    type Write = unsafe extern "C" fn(c_int, *const c_void, usize) -> isize;
    // SAFETY: The bytes are valid.
    let written =
        unsafe { ours::<Write>(c"write")(descriptor, bytes.as_ptr().cast(), bytes.len()) };
    assert_eq!(written, isize::try_from(bytes.len()).unwrap());
}

fn read(descriptor: c_int) -> Vec<u8> {
    type Read = unsafe extern "C" fn(c_int, *mut c_void, usize, i64) -> isize;
    let mut bytes = vec![0; 100];
    let room = bytes.as_mut_ptr().cast();
    // SAFETY: There is room for that many bytes.
    let length = unsafe { ours::<Read>(c"pread64")(descriptor, room, bytes.len(), 0) };
    bytes.truncate(usize::try_from(length).unwrap());
    bytes
}

fn names(folder: &Path) -> Vec<String> {
    type OpenFolder = unsafe extern "C" fn(*const i8) -> *mut libc::DIR;
    type ReadFolder = unsafe extern "C" fn(*mut libc::DIR) -> *mut libc::dirent64;
    type CloseFolder = unsafe extern "C" fn(*mut libc::DIR) -> c_int;
    let mut names = Vec::new();
    // SAFETY: The path is valid, and the folder stays open until the end.
    unsafe {
        let folder = ours::<OpenFolder>(c"opendir")(text(folder).as_ptr());
        assert!(!folder.is_null());
        loop {
            let entry = ours::<ReadFolder>(c"readdir64")(folder);
            if entry.is_null() {
                break;
            }
            let name = CStr::from_ptr((&raw const (*entry).d_name).cast());
            names.push(name.to_str().unwrap().to_owned());
        }
        assert_eq!(ours::<CloseFolder>(c"closedir")(folder), 0);
    }
    names.retain(|name| name != "." && name != "..");
    names.sort_unstable();
    names
}

/// The only test here, because the shared memory belongs to the whole process.
#[test]
fn calls_lead_to_the_encrypted_files() {
    let folder = tempfile::tempdir().unwrap();
    let (visible, protected) = (folder.path().join("visible"), folder.path().join("hidden"));
    let data = protected.join("profile-1").join("data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(protected.join("profile-1").join("names")).unwrap();
    create_shared().unwrap();
    let secret = shared::secret().unwrap();
    let folders = [visible.to_str().unwrap(), protected.to_str().unwrap()];
    secret.set_folders(folders).unwrap();
    let name = shared::name("profile-1").unwrap();
    secret.add_profile(&name, &[1; 32]).unwrap();
    shared::public().unwrap().activate();
    confirm_close();

    let profile = visible.join("profile-1");
    long_names_are_listed(&profile);
    damaged_files_can_be_emptied(&profile, &data);
    nothing_gets_around(&profile, &data);
}

/// The C library has less room for the entry than such a name needs.
fn long_names_are_listed(profile: &Path) {
    let mut expected: Vec<_> = (0..40).map(|number| format!("{number:0>250}")).collect();
    expected.push("short".to_owned());
    for name in &expected {
        close(open(&profile.join(name), libc::O_CREAT | libc::O_WRONLY));
    }
    assert_eq!(names(profile), expected);
}

fn damaged_files_can_be_emptied(profile: &Path, data: &Path) {
    let before = files(data);
    let file = profile.join("damaged");
    close(open(&file, libc::O_CREAT | libc::O_WRONLY));
    let mut created = files(data);
    created.retain(|name| !before.contains(name));
    fs::write(data.join(&created[0]), [7; 5000]).unwrap();
    assert_eq!(open(&file, libc::O_RDWR), -1);
    let descriptor = open(&file, libc::O_RDWR | libc::O_TRUNC);
    assert!(descriptor >= 0);
    write(descriptor, CONTENT);
    assert_eq!(read(descriptor), CONTENT);
    close(descriptor);
}

fn nothing_gets_around(profile: &Path, data: &Path) {
    type Call = unsafe extern "C" fn(c_long, usize, usize, usize, usize, usize, usize) -> c_long;
    type Find = unsafe extern "C" fn(*mut c_void, *const i8) -> *mut c_void;
    let call = ours::<Call>(c"syscall");
    let encrypted = open(&profile.join("target"), libc::O_CREAT | libc::O_RDWR);
    let file = usize::try_from(encrypted).unwrap();
    // SAFETY: The bytes are valid.
    let written = unsafe {
        let start = CONTENT.as_ptr() as usize;
        call(libc::SYS_write, file, start, CONTENT.len(), 0, 0, 0)
    };
    assert_eq!(written, -1);
    // The third argument is no file here, even if there is one with this number.
    let outside = open(
        &data.with_file_name("readable"),
        libc::O_CREAT | libc::O_RDWR,
    );
    let bytes = vec![7_u8; file];
    // SAFETY: The bytes are valid.
    let written = unsafe {
        let outside = usize::try_from(outside).unwrap();
        call(
            libc::SYS_write,
            outside,
            bytes.as_ptr() as usize,
            file,
            0,
            0,
            0,
        )
    };
    assert_eq!(written, c_long::try_from(file).unwrap());
    close(outside);
    close(encrypted);

    // SAFETY: The name is valid.
    let found = unsafe { ours::<Find>(c"dlsym")(libc::RTLD_DEFAULT, c"write".as_ptr()) };
    assert_eq!(found.cast_const(), ours::<*const c_void>(c"write"));

    let below = open(profile, libc::O_DIRECTORY | libc::O_RDONLY);
    let before = files(data);
    let flags = libc::O_CREAT | libc::O_WRONLY;
    assert_eq!(open_at(below, c"readable", flags), -1);
    assert_eq!(files(data), before);
    close(below);
}

fn files(folder: &Path) -> Vec<String> {
    let names = fs::read_dir(folder).unwrap().map(|entry| {
        let name = entry.unwrap().file_name();
        name.into_string().unwrap()
    });
    names.collect()
}
