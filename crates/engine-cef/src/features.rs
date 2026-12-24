//! Switches parts of Chromium on and off that it decides about with its features, its own flags for what
//! is new or being tried out. Chromium reads them only once, while it starts.

use cef::{CefString, CommandLine, ImplCommandLine};

/// Writes own text into PDFs. Chromium has the complete tool, but does not offer it yet. This can go once
/// `PdfInk2` has `text-annotations` on its own.
const PDF_TEXT: &str = "PdfInk2:text-annotations/true";
/// A button for PDFs that needs an account at Google. Without one, a click ends Meow.
const PDF_TO_GOOGLE_DRIVE: &str = "PdfSaveToDrive";

/// What fits to no other part of Meow.
pub(crate) fn configure(command_line: &CommandLine) {
    enable(command_line, &[PDF_TEXT]);
    disable(command_line, &[PDF_TO_GOOGLE_DRIVE]);
}

pub(crate) fn enable(command_line: &CommandLine, features: &[&str]) {
    extend(command_line, "enable-features", features);
}

pub(crate) fn disable(command_line: &CommandLine, features: &[&str]) {
    extend(command_line, "disable-features", features);
}

/// Adds to the list in a switch. CEF already disables features that crash without Chrome's own window.
fn extend(command_line: &CommandLine, switch: &str, more: &[&str]) {
    let switch = CefString::from(switch);
    let existing = CefString::from(&command_line.switch_value(Some(&switch))).to_string();
    let mut all: Vec<&str> = existing
        .split(',')
        .filter(|entry| !entry.is_empty())
        .collect();
    all.extend(more);
    command_line.remove_switch(Some(&switch));
    let all = CefString::from(all.join(",").as_str());
    command_line.append_switch_with_value(Some(&switch), Some(&all));
}
