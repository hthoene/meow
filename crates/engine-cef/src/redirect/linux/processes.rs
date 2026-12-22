//! Gives the shared memory to the other processes of Meow. No other program gets it, not even one that
//! Meow starts, and no name leads to it.

use std::{
    ffi::{CStr, c_char, c_int},
    fs, io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    path::Path,
    ptr::null_mut,
    sync::{
        OnceLock,
        atomic::{AtomicI32, Ordering::Relaxed},
    },
};

use super::{Replacement, descriptors::text, paths::as_path, replacements};
use crate::redirect::{
    Role,
    shared::{ALL_BYTES, Public, SECRET_OFFSET, Secret, keep},
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![c"execv": execv, c"execvp": execvp];

const NAME: &CStr = c"meow-profiles";
const FIRST_NUMBER: c_int = 500;
/// How Chromium names its own program when it starts other processes.
const OWN_PROGRAM: &str = "/proc/self/exe";

/// The descriptor that other processes get, or -1. It can only read.
static FOR_OTHERS: AtomicI32 = AtomicI32::new(-1);

/// Chromium closes all descriptors that it does not know before it starts a process.
pub(super) fn keeps(descriptor: RawFd) -> bool {
    descriptor >= 0 && descriptor == FOR_OTHERS.load(Relaxed)
}

/// Other processes find the descriptor on their own.
pub(in crate::redirect) fn switch_value() -> String {
    String::new()
}

/// Creates the memory. Called once by the main process.
#[expect(unsafe_code, reason = "the standard library knows no shared memory")]
pub(in crate::redirect) fn create_shared() -> io::Result<()> {
    // SAFETY: The name ends with a zero.
    let memory = unsafe { libc::memfd_create(NAME.as_ptr(), libc::MFD_CLOEXEC) };
    if memory < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: The descriptor is new and belongs to nobody else.
    let memory = fs::File::from(unsafe { OwnedFd::from_raw_fd(memory) });
    memory.set_len(u64::try_from(ALL_BYTES).map_err(io::Error::other)?)?;
    let access = libc::PROT_READ | libc::PROT_WRITE;
    let start = map(&memory, 0, ALL_BYTES, access)?;
    // SAFETY: The memory is that large, starts with zeros and stays until the process ends. Both parts
    // consist of atomic numbers.
    let (public, secret) = unsafe {
        let secret = start.byte_add(SECRET_OFFSET);
        (&*start.cast::<Public>(), &*secret.cast::<Secret>())
    };
    keep(public, Some(secret));
    let read_only = fs::File::open(format!("/proc/self/fd/{}", memory.as_raw_fd()))?;
    // Chromium gives the first numbers to its own descriptors when it starts a process.
    let command = libc::F_DUPFD_CLOEXEC;
    // SAFETY: The call takes no pointers.
    let for_others = unsafe { libc::fcntl(read_only.as_raw_fd(), command, FIRST_NUMBER) };
    if for_others < 0 {
        return Err(io::Error::last_os_error());
    }
    FOR_OTHERS.store(for_others, Relaxed);
    Ok(())
}

/// Takes over the memory that the main process created. Called before Chromium does anything.
#[expect(unsafe_code, reason = "the standard library knows no shared memory")]
pub(super) fn receive_shared(role: Role) -> io::Result<()> {
    let memory = find()?.ok_or(io::ErrorKind::NotFound)?;
    let public = map(&memory, 0, size_of::<Public>(), libc::PROT_READ)?;
    // SAFETY: The main process has created the memory with this content. It is never unmapped.
    let public = unsafe { &*public.cast::<Public>() };
    let secret = if role == Role::OpensFiles {
        let secret = map(&memory, SECRET_OFFSET, size_of::<Secret>(), libc::PROT_READ)?;
        // SAFETY: See above.
        Some(unsafe { &*secret.cast::<Secret>() })
    } else {
        None
    };
    keep(public, secret);
    // Nobody gets at the rest any more once the memory is closed.
    Ok(())
}

fn find() -> io::Result<Option<OwnedFd>> {
    let wanted = format!("/memfd:{}", NAME.to_string_lossy());
    for entry in fs::read_dir("/proc/self/fd")?.flatten() {
        let link = fs::read_link(entry.path()).unwrap_or_default();
        let is_wanted = link.to_string_lossy().starts_with(&wanted);
        let descriptor = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse().ok());
        if let Some(descriptor) = descriptor.filter(|_| is_wanted) {
            // SAFETY: The main process has passed it to this one, where nobody else knows it.
            #[expect(unsafe_code, reason = "the number comes from another process")]
            return Ok(Some(unsafe { OwnedFd::from_raw_fd(descriptor) }));
        }
    }
    Ok(None)
}

#[expect(unsafe_code, reason = "the standard library knows no shared memory")]
fn map(
    memory: &impl AsRawFd,
    offset: usize,
    length: usize,
    access: c_int,
) -> io::Result<*mut libc::c_void> {
    let offset = libc::off64_t::try_from(offset).map_err(io::Error::other)?;
    let descriptor = memory.as_raw_fd();
    // SAFETY: The system chooses a free place.
    let start = unsafe {
        libc::mmap64(
            null_mut(),
            length,
            access,
            libc::MAP_SHARED,
            descriptor,
            offset,
        )
    };
    if start == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: The memory was just mapped. If the system refuses, a dump could contain it.
    unsafe { libc::madvise(start, length, libc::MADV_DONTDUMP) };
    Ok(start)
}

/// Whether a process of Meow has a file in this folder open. The ones in the sandbox do not tell, but
/// they only have files that the main process has as well.
pub(in crate::redirect) fn is_used(folder: &Path) -> bool {
    let Some(processes) = fs::read_dir("/proc").ok() else {
        return true;
    };
    processes.flatten().any(|process| {
        let program = fs::read_link(process.path().join("exe"));
        program.is_ok_and(|program| is_own_program(&program))
            && fs::read_dir(process.path().join("fd")).is_ok_and(|mut open| {
                open.any(|file| {
                    let path = file.and_then(|file| fs::read_link(file.path()));
                    path.is_ok_and(|path| path.starts_with(folder))
                })
            })
    })
}

fn is_own_program(path: &Path) -> bool {
    static PROGRAM: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    let program = PROGRAM.get_or_init(|| std::env::current_exe().ok());
    path == Path::new(OWN_PROGRAM) || program.as_deref() == Some(path)
}

/// Lets the next program of this process have the memory if it is Meow.
///
/// # Safety
///
/// The path has to be valid.
#[expect(unsafe_code, reason = "called right before another program starts")]
unsafe fn pass_on(path: *const c_char) {
    let descriptor = FOR_OTHERS.load(Relaxed);
    // SAFETY: The caller vouches for the path.
    if descriptor >= 0 && is_own_program(as_path(unsafe { text(path) })) {
        // SAFETY: The call takes no pointers. Without the flag, the descriptor stays open.
        unsafe { libc::fcntl(descriptor, libc::F_SETFD, 0) };
    }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn execv(path: *const c_char, arguments: *const *const c_char) -> c_int {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        pass_on(path);
        libc::execv(path, arguments)
    }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn execvp(path: *const c_char, arguments: *const *const c_char) -> c_int {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        pass_on(path);
        libc::execvp(path, arguments)
    }
}
