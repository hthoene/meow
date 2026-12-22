//! File length and the places where `unsafe` may be allowed.

use std::path::Path;

use crate::{error::Error, files::read, runner::Step};

const MAX_LINES: usize = 400;
const SOURCES: [&str; 6] = ["rs", "ts", "js", "mjs", "css", "html"];
const VENDORED: &str = "ui/vendor/";
/// Nobody edits it, and its length follows from the Rust types.
const GENERATED: &str = "ui/src/protocol.ts";
const UNSAFE_CRATES: [&str; 2] = ["crates/engine-cef/", "crates/platform/"];
/// Split, so that this file does not match itself.
const UNSAFE_LINT: &str = concat!("unsafe", "_code");

pub(super) fn check(root: &Path) -> Result<Vec<String>, Error> {
    let listed = Step::new(
        "files",
        "git ls-files --cached --others --exclude-standard --deduplicate",
    )
    .run(root)?;
    let mut broken = Vec::new();
    for path in listed.lines().filter(|path| is_source(path)) {
        let file = root.join(path);
        // Git still lists files that are deleted but not committed yet.
        if file.exists() {
            broken.extend(check_file(path, &read(&file)?));
        }
    }
    Ok(broken)
}

fn is_source(path: &str) -> bool {
    let extension = Path::new(path).extension().and_then(|name| name.to_str());
    !path.starts_with(VENDORED) && extension.is_some_and(|name| SOURCES.contains(&name))
}

fn check_file(path: &str, content: &str) -> Vec<String> {
    let mut broken = Vec::new();
    let lines = content.lines().count();
    if lines > MAX_LINES && path != GENERATED {
        broken.push(format!("{path}: {lines} lines, at most {MAX_LINES}"));
    }
    let may_be_unsafe = UNSAFE_CRATES.iter().any(|folder| path.starts_with(folder));
    if !may_be_unsafe && content.contains(UNSAFE_LINT) {
        broken.push(format!(
            "{path}: only engine-cef and platform may use unsafe"
        ));
    }
    broken
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_the_length_of_a_file() {
        assert!(check_file("crates/core/src/lib.rs", &"\n".repeat(MAX_LINES)).is_empty());
        let broken = check_file("crates/core/src/lib.rs", &"\n".repeat(MAX_LINES + 1));
        assert_eq!(broken.len(), 1);
    }

    #[test]
    fn allows_unsafe_only_next_to_foreign_code() {
        let content = format!("#![expect({UNSAFE_LINT}, reason = \"\")]");
        assert!(check_file("crates/platform/src/windows.rs", &content).is_empty());
        assert_eq!(check_file("crates/core/src/lib.rs", &content).len(), 1);
    }

    #[test]
    fn skips_vendored_and_other_files() {
        assert!(is_source("ui/src/main.ts"));
        assert!(!is_source("ui/vendor/theme/base.css"));
        assert!(!is_source("ui/package-lock.json"));
    }
}
