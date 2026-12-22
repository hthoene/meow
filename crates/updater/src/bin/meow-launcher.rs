//! Starts the current version of Meow. See `meow_updater` for how versions are switched.
#![windows_subsystem = "windows"]

use std::{env, ffi::OsString, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let result = env::current_exe().map(|path| meow_updater::run_launcher(&path, &args));
    match result {
        Ok(Ok(true)) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
