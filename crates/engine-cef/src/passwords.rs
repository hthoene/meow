//! Lets Chromium read passwords from a file that another browser wrote.
//!
//! Chromium reads the file in a process of its own and stores the passwords encrypted. Meow only tells it
//! which file, and learns how many there were.

use std::path::{Path, PathBuf};

use cef::{
    Browser, CefString, CefStringList, DialogHandler, FileDialogCallback, FileDialogMode,
    ImplDialogHandler, ImplFileDialogCallback, WrapDialogHandler, rc::Rc, wrap_dialog_handler,
};
use meow_core::{ImportProblem, Imported, ProfileEvent, ProfileId};
use serde::Deserialize;

use crate::{
    hidden_page::{Outcome, Purpose},
    state::{self, State},
};

/// The smallest file of the page that may change passwords.
pub(crate) const PAGE: &str = "chrome://password-manager/strings.m.js";
/// Chromium starts a process for the file and waits for the storage of passwords.
pub(crate) const TIMEOUT_MILLISECONDS: i64 = 120_000;

/// Passwords must not get out of the page, and some of its answers contain them.
pub(crate) const SCRIPT: &str = "(async () => {
  const passwords = chrome.passwordsPrivate;
  passwords.resetImporter(false);
  let result = await passwords.importPasswords('DEVICE');
  let kept = 0;
  if (result.status === 'CONFLICTS') {
    kept = result.displayedEntries.length;
    result = await passwords.continueImport([]);
  }
  passwords.resetImporter(false);
  return {
    status: result.status,
    added: result.numberImported,
    kept,
    leftOut: result.displayedEntries.length,
  };
})()";

/// What the script returns.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    status: String,
    added: u32,
    kept: u32,
    left_out: u32,
}

impl State {
    pub(crate) fn import_passwords(&self, profile: ProfileId, file: &Path) {
        if let Some(profile) = self.profile(profile) {
            self.call_from_page(&profile, &Purpose::ImportPasswords(file.to_owned()));
        }
    }

    /// Chromium only takes a file that somebody chooses in a dialog.
    fn chosen_file(&self, call: u32) -> Option<PathBuf> {
        match self.purpose_of(call)? {
            Purpose::ImportPasswords(file) => Some(file),
            _ => None,
        }
    }

    pub(crate) fn report_passwords(&self, profile: ProfileId, outcome: &Outcome) {
        let event = ProfileEvent::PasswordsImported(imported(outcome));
        self.emit_for_profile(profile, event);
    }
}

fn imported(outcome: &Outcome) -> Imported {
    let failed = |problem| Imported::Failed { problem };
    let answer = match outcome {
        Outcome::Done(answer) => Answer::deserialize(answer).ok(),
        Outcome::Canceled | Outcome::Failed => None,
    };
    let Some(answer) = answer else {
        return failed(ImportProblem::NotStored);
    };
    match &*answer.status {
        "SUCCESS" => Imported::Done {
            added: answer.added,
            kept: answer.kept,
            left_out: answer.left_out,
        },
        "BAD_FORMAT" => failed(ImportProblem::Damaged),
        "MAX_FILE_SIZE" | "NUM_PASSWORDS_EXCEEDED" => failed(ImportProblem::TooLarge),
        "IO_ERROR" | "DISMISSED" => failed(ImportProblem::Unreadable),
        _ => failed(ImportProblem::NotStored),
    }
}

// Answers the dialog that a hidden page opens. No other page ever gets this.
wrap_dialog_handler! {
    pub(crate) struct ChosenFile {
        call: u32,
    }

    impl DialogHandler {
        fn on_file_dialog(
            &self,
            _browser: Option<&mut Browser>,
            _mode: FileDialogMode,
            _title: Option<&CefString>,
            _default_file_path: Option<&CefString>,
            _accept_filters: Option<&mut CefStringList>,
            _accept_extensions: Option<&mut CefStringList>,
            _accept_descriptions: Option<&mut CefStringList>,
            callback: Option<&mut FileDialogCallback>,
        ) -> i32 {
            let Some(callback) = callback else { return 0 };
            let file = state::with(|state| state.chosen_file(self.call)).flatten();
            match file.as_deref().and_then(Path::to_str) {
                Some(file) => {
                    let mut files = CefStringList::new();
                    files.append(file);
                    callback.cont(Some(&mut files));
                }
                None => callback.cancel(),
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_answer_of_chromium_says_what_became_of_the_file() {
        let answer = |status: &str| json!({"status": status, "added": 3, "kept": 1, "leftOut": 2});
        let import = |status| imported(&Outcome::Done(answer(status)));
        let done = Imported::Done {
            added: 3,
            kept: 1,
            left_out: 2,
        };
        assert_eq!(import("SUCCESS"), done);
        let problem = ImportProblem::Damaged;
        assert_eq!(import("BAD_FORMAT"), Imported::Failed { problem });
        let problem = ImportProblem::NotStored;
        assert_eq!(import("NEW"), Imported::Failed { problem });
        assert_eq!(imported(&Outcome::Failed), Imported::Failed { problem });
    }
}
