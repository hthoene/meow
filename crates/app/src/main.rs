//! Starts Meow on Linux and macOS.

#[cfg(not(target_os = "windows"))]
fn main() -> std::process::ExitCode {
    // Without it, Meow works as well and only needs more memory.
    let _agreed = meow_platform::return_unused_memory();
    meow_app::main()
}

/// The sandbox needs CEF's own executable, which loads the library of this crate.
#[cfg(target_os = "windows")]
fn main() -> std::process::ExitCode {
    std::process::ExitCode::FAILURE
}
