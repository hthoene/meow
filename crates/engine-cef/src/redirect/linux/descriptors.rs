//! Which descriptors lead to encrypted files, also after they were copied, sent or closed.

use std::{
    ffi::{CStr, c_char, c_int, c_long, c_void},
    io,
    os::fd::RawFd,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

use libc::{msghdr, ssize_t, stat64};
use meow_files::RawFile;
use tracing::error;

use super::{Replacement, answer, fail_with, processes, replacements};
use crate::redirect::{
    open_files::{Identity, OpenFile, Table},
    place::Target,
    shared,
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    c"close": close,
    c"dup": dup,
    c"dup2": dup2,
    c"fcntl": fcntl,
    c"fcntl64": fcntl,
    c"syscall": syscall,
    c"dlsym": dlsym,
    c"sendmsg": sendmsg,
    c"recvmsg": recvmsg,
];

/// Chromium raises its own limit to 8192.
const MAX_DESCRIPTORS: usize = 65536;
static OPEN: Table<OpenFile, MAX_DESCRIPTORS> = Table::new();

pub(super) fn find(descriptor: RawFd) -> Option<Arc<OpenFile>> {
    OPEN.get(usize::try_from(descriptor).ok()?)
}

fn remember(descriptor: RawFd, file: Arc<OpenFile>) -> io::Result<()> {
    let index = usize::try_from(descriptor).map_err(io::Error::other)?;
    OPEN.set(index, file)
}

fn forget(descriptor: RawFd) {
    if let Ok(index) = usize::try_from(descriptor) {
        OPEN.remove(index);
    }
}

/// A descriptor as the system knows it.
pub(super) struct Descriptor(pub(super) RawFd);

impl Descriptor {
    #[expect(unsafe_code, reason = "the descriptor belongs to Chromium")]
    fn status(&self) -> io::Result<stat64> {
        // SAFETY: A status consists of numbers.
        let mut status = unsafe { std::mem::zeroed() };
        // SAFETY: The system writes a status there.
        match unsafe { libc::fstat64(self.0, &raw mut status) } {
            0 => Ok(status),
            _ => Err(io::Error::last_os_error()),
        }
    }

    /// How it was opened.
    #[expect(unsafe_code, reason = "the standard library does not tell")]
    fn flags(&self) -> c_int {
        // SAFETY: The call takes no pointers.
        unsafe { libc::fcntl(self.0, libc::F_GETFL) }
    }
}

fn is_file(status: &stat64) -> bool {
    status.st_mode & libc::S_IFMT == libc::S_IFREG
}

fn identity(status: &stat64) -> Identity {
    (status.st_dev, status.st_ino)
}

/// The system may do less than asked for, or nothing because of a signal.
fn repeat(mut step: impl FnMut(usize) -> ssize_t, length: usize) -> io::Result<usize> {
    let mut done = 0;
    while done < length {
        match usize::try_from(step(done)) {
            Ok(0) => break,
            Ok(more) => done += more,
            Err(_) => {
                let cause = io::Error::last_os_error();
                if cause.kind() != io::ErrorKind::Interrupted {
                    return Err(cause);
                }
            }
        }
    }
    Ok(done)
}

fn at(offset: u64, done: usize) -> i64 {
    // Files are never that large.
    let done = u64::try_from(done).unwrap_or_default();
    i64::try_from(offset + done).unwrap_or(i64::MAX)
}

impl RawFile for Descriptor {
    #[expect(unsafe_code, reason = "the descriptor belongs to Chromium")]
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
        let length = buffer.len();
        let read = |done| {
            let rest = buffer.get_mut(done..).unwrap_or_default();
            // SAFETY: The system writes at most as much as the buffer can hold.
            unsafe {
                libc::pread64(
                    self.0,
                    rest.as_mut_ptr().cast(),
                    rest.len(),
                    at(offset, done),
                )
            }
        };
        repeat(read, length)
    }

    #[expect(unsafe_code, reason = "the descriptor belongs to Chromium")]
    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<()> {
        let write = |done| {
            let rest = bytes.get(done..).unwrap_or_default();
            // SAFETY: The system reads only what the slice contains.
            unsafe { libc::pwrite64(self.0, rest.as_ptr().cast(), rest.len(), at(offset, done)) }
        };
        if repeat(write, bytes.len())? < bytes.len() {
            return Err(io::ErrorKind::WriteZero.into());
        }
        Ok(())
    }

    fn size(&self) -> io::Result<u64> {
        let size = self.status()?.st_size;
        u64::try_from(size).map_err(io::Error::other)
    }

    #[expect(unsafe_code, reason = "the descriptor belongs to Chromium")]
    fn set_size(&self, size: u64) -> io::Result<()> {
        // SAFETY: The call takes no pointers.
        match unsafe { libc::ftruncate64(self.0, at(size, 0)) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

/// Tells a process that receives a descriptor that everything written goes to the end. For files, the
/// flag has no meaning of its own.
const APPENDS: c_int = libc::O_NONBLOCK;

/// How the system has to open a file, because blocks are read before they change. Emptying it and
/// writing to its end works differently for encrypted files.
pub(super) fn flags_for_system(flags: c_int) -> c_int {
    let mark = if flags & libc::O_APPEND == 0 {
        0
    } else {
        APPENDS
    };
    let flags = flags & !(libc::O_APPEND | libc::O_TRUNC | APPENDS) | mark;
    if flags & libc::O_ACCMODE == libc::O_WRONLY {
        flags & !libc::O_ACCMODE | libc::O_RDWR
    } else {
        flags
    }
}

/// Takes over a file of a protected profile that the system opened. Closes it if that fails.
pub(super) fn adopt(descriptor: RawFd, flags: c_int, target: &Target) -> c_int {
    let result = try_adopt(descriptor, flags, target);
    if result.is_err() {
        close_for_system(descriptor);
    }
    answer(result.map(|()| descriptor))
}

fn try_adopt(descriptor: RawFd, flags: c_int, target: &Target) -> io::Result<()> {
    // By the time the first profile opens, Chromium has closed many files.
    if !KNOWS_CLOSE.load(Relaxed) {
        error!("Chromium closes files on its own");
        return Err(io::ErrorKind::Unsupported.into());
    }
    let file = Descriptor(descriptor);
    let status = file.status()?;
    if !is_file(&status) {
        return Ok(());
    }
    let can_write = flags & libc::O_ACCMODE != libc::O_RDONLY;
    let appends = flags & libc::O_APPEND != 0;
    let open = OpenFile::new(&target.place, identity(&status), &file, appends, can_write)?;
    if flags & libc::O_TRUNC != 0 && can_write {
        open.content()?.resize(&file, 0)?;
    }
    remember(descriptor, Arc::new(open))
}

/// Not `libc::close`, which can lead to the one of Chromium and from there back to ours.
#[expect(unsafe_code, reason = "closes what Chromium wants to close")]
fn close_for_system(descriptor: RawFd) -> c_int {
    // SAFETY: Whoever calls this gives up the descriptor.
    let result = unsafe { libc::syscall(libc::SYS_close, descriptor) };
    c_int::try_from(result).unwrap_or(-1)
}

pub(super) extern "C" fn close(descriptor: c_int) -> c_int {
    if processes::keeps(descriptor) {
        return 0;
    }
    forget(descriptor);
    close_for_system(descriptor)
}

/// The copy leads to the same file and shares its position.
fn copied(from: c_int, to: c_int) -> c_int {
    if to >= 0 && to != from {
        forget(to);
        if let Some(file) = find(from)
            && let Err(cause) = remember(to, file)
        {
            close_for_system(to);
            return super::fail(&cause);
        }
    }
    to
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
extern "C" fn dup(descriptor: c_int) -> c_int {
    // SAFETY: The call takes no pointers.
    copied(descriptor, unsafe { libc::dup(descriptor) })
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
extern "C" fn dup2(descriptor: c_int, to: c_int) -> c_int {
    // SAFETY: The call takes no pointers.
    copied(descriptor, unsafe { libc::dup2(descriptor, to) })
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn fcntl(descriptor: c_int, command: c_int, argument: usize) -> c_int {
    // SAFETY: Chromium passes what the command needs.
    let result = unsafe { libc::fcntl(descriptor, command, argument) };
    match command {
        libc::F_DUPFD | libc::F_DUPFD_CLOEXEC => copied(descriptor, result),
        _ => result,
    }
}

/// Chromium closes descriptors directly after it started a process.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn syscall(
    number: c_long,
    first: usize,
    second: usize,
    third: usize,
    fourth: usize,
    fifth: usize,
    sixth: usize,
) -> c_long {
    if number == libc::SYS_close
        && let Ok(descriptor) = c_int::try_from(first)
    {
        return close(descriptor).into();
    }
    // SAFETY: Chromium passes what the call needs. The others are ignored.
    unsafe { libc::syscall(number, first, second, third, fourth, fifth, sixth) }
}

/// Whether Chromium closes files with [`close`]. Otherwise the number of a closed file could belong to
/// something else later, which would then be encrypted.
static KNOWS_CLOSE: AtomicBool = AtomicBool::new(false);

/// Chromium looked for `close` before, and that place leads here now.
pub(super) fn confirm_close() {
    KNOWS_CLOSE.store(true, Relaxed);
}

/// Chromium has a function `close` of its own, which looks for the one of the C library here.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: Names end with a zero.
    if unsafe { CStr::from_ptr(name) } == c"close" {
        KNOWS_CLOSE.store(true, Relaxed);
        return close as *mut c_void;
    }
    // SAFETY: Chromium passes valid arguments.
    unsafe { libc::dlsym(library, name) }
}

/// Files can go to another process, for example those of a page.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn sendmsg(socket: c_int, message: *const msghdr, flags: c_int) -> ssize_t {
    if shared::active().is_some() {
        // SAFETY: Chromium passes a valid message.
        for descriptor in unsafe { descriptors(message) } {
            if let Some(file) = find(descriptor)
                && let Err(cause) = file.hand_over()
            {
                return super::fail(&cause);
            }
        }
    }
    // SAFETY: See above.
    unsafe { libc::sendmsg(socket, message, flags) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn recvmsg(socket: c_int, message: *mut msghdr, flags: c_int) -> ssize_t {
    // SAFETY: Chromium passes room for a message.
    let result = unsafe { libc::recvmsg(socket, message, flags) };
    if result < 0 || shared::active().is_none() {
        return result;
    }
    // SAFETY: The system has filled in the message.
    for descriptor in unsafe { descriptors(message) } {
        forget(descriptor);
        if let Err(cause) = receive(descriptor) {
            // Chromium would close it, but nobody must use it before.
            close_for_system(descriptor);
            return super::fail(&cause);
        }
    }
    result
}

fn receive(descriptor: RawFd) -> io::Result<()> {
    let file = Descriptor(descriptor);
    let status = file.status()?;
    if !is_file(&status) {
        return Ok(());
    }
    let flags = file.flags();
    let appends = flags & APPENDS != 0;
    let can_write = flags & libc::O_ACCMODE != libc::O_RDONLY;
    match OpenFile::received(identity(&status), &file, appends, can_write) {
        Some(file) => remember(descriptor, Arc::new(file)),
        None => Ok(()),
    }
}

/// The descriptors in a message.
///
/// # Safety
///
/// The message has to be valid.
#[expect(unsafe_code, reason = "reads the structures of a message")]
unsafe fn descriptors(message: *const msghdr) -> Vec<RawFd> {
    let mut found = Vec::new();
    // SAFETY: The caller vouches for the message.
    let mut header = unsafe { libc::CMSG_FIRSTHDR(message) };
    while !header.is_null() {
        // SAFETY: The macros of the system return null or a part of the message.
        let (part, content) = unsafe { (&*header, libc::CMSG_DATA(header)) };
        if part.cmsg_level == libc::SOL_SOCKET && part.cmsg_type == libc::SCM_RIGHTS {
            let start = content as usize - header as usize;
            let count = part.cmsg_len.saturating_sub(start) / size_of::<RawFd>();
            // SAFETY: The part contains that many descriptors, which need not be aligned.
            let read = |index| unsafe { content.cast::<RawFd>().add(index).read_unaligned() };
            found.extend((0..count).map(read));
        }
        // SAFETY: See above.
        header = unsafe { libc::CMSG_NXTHDR(message, header) };
    }
    found
}

/// The path that Chromium passed. Empty if there is none.
///
/// # Safety
///
/// The text has to be valid until the end of the call, and end with a zero.
#[expect(unsafe_code, reason = "reads a text of Chromium")]
pub(super) unsafe fn text<'a>(text: *const c_char) -> &'a CStr {
    if text.is_null() {
        return c"";
    }
    // SAFETY: The caller vouches for the text.
    unsafe { CStr::from_ptr(text) }
}

/// Says that something does not work with encrypted files.
pub(super) fn unsupported<T: super::Failure>() -> T {
    fail_with(libc::ENOSYS)
}
