//! Where Meow writes down what went wrong.

use std::{
    fs::{self, File, OpenOptions},
    io,
    panic::{self, PanicHookInfo},
    path::Path,
    sync::Mutex,
};

use tracing::{Level, error, info, warn};
use tracing_subscriber::fmt;

const FILE: &str = "meow.log";
const PREVIOUS_FILE: &str = "meow.old.log";
const MAX_SIZE_BYTES: u64 = 1024 * 1024;

/// Development builds write to the terminal. Others have none and use a file in the data folder.
pub(crate) fn start(data: &Path) {
    if cfg!(debug_assertions) {
        start_in_terminal(Level::DEBUG);
    } else {
        match open(data) {
            Ok(file) => fmt()
                .with_writer(Mutex::new(file))
                .with_ansi(false)
                .with_max_level(Level::INFO)
                .init(),
            Err(cause) => {
                start_in_terminal(Level::WARN);
                warn!(kind = ?cause.kind(), "cannot write the log file");
            }
        }
    }
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |panic| {
        report(panic);
        default(panic);
    }));
    info!(
        version = env!("CARGO_PKG_VERSION"),
        system = std::env::consts::OS,
        "starting"
    );
}

fn start_in_terminal(level: Level) {
    fmt().with_writer(io::stderr).with_max_level(level).init();
}

/// Leaves out the message, because it may quote an address.
fn report(panic: &PanicHookInfo<'_>) {
    if let Some(place) = panic.location() {
        error!(file = place.file(), line = place.line(), "panicked");
    }
}

/// Continues the file, or starts a new one if it got too long.
fn open(folder: &Path) -> io::Result<File> {
    fs::create_dir_all(folder)?;
    let path = folder.join(FILE);
    if fs::metadata(&path).is_ok_and(|file| file.len() > MAX_SIZE_BYTES) {
        fs::rename(&path, folder.join(PREVIOUS_FILE))?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}
