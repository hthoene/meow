//! Finds and starts other programs, for example for mails.

use meow_core::Programs;
use tracing::warn;

use crate::files::run;

/// Those of the system.
#[derive(Debug)]
pub(crate) struct SystemPrograms;

impl Programs for SystemPrograms {
    fn find(&self, scheme: String, found: Box<dyn FnOnce(Option<String>) + Send>) {
        run("find program", move || {
            found(meow_platform::program_for(&scheme));
        });
    }

    fn open(&self, address: String) {
        run("open program", move || {
            if !meow_platform::open_address(&address) {
                warn!("the system did not open an address");
            }
        });
    }
}
