//! The clipboard, which all programs share.

use std::sync::{Mutex, PoisonError};

use meow_module_api::{Error, ErrorKind, Result, system};

/// Connects to the clipboard when it is first needed and stays connected, because on Linux the text
/// belongs to the program that copied it.
#[derive(Default)]
#[expect(missing_debug_implementations, reason = "the connection has none")]
pub struct Clipboard(Mutex<Option<arboard::Clipboard>>);

impl Clipboard {
    fn with<T>(
        &self,
        action: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Result<T, arboard::Error> {
        let mut connection = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let clipboard = match &mut *connection {
            Some(clipboard) => clipboard,
            none => none.insert(arboard::Clipboard::new()?),
        };
        action(clipboard)
    }
}

impl system::Clipboard for Clipboard {
    fn read_text(&self) -> Result<Option<String>> {
        match self.with(arboard::Clipboard::get_text) {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(cause) => Err(failure(&cause)),
        }
    }

    fn write_text(&self, text: &str) -> Result<()> {
        let written = self.with(|clipboard| clipboard.set_text(text));
        written.map_err(|cause| failure(&cause))
    }
}

fn failure(cause: &arboard::Error) -> Error {
    Error::new(
        ErrorKind::Other,
        format!("the clipboard cannot be used: {cause}"),
    )
}
