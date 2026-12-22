//! Updates the copy of the slop2gether theme in `ui/vendor`.

mod selection;

use std::{
    collections::BTreeMap,
    fmt, fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{error::Error, runner::Step};

const REPOSITORY: &str = "https://github.com/hthoene/slop2gether-theme";
const CLONE: &str = "git clone --quiet --depth 1 --branch main --config core.autocrlf=false \
                     https://github.com/hthoene/slop2gether-theme target/slop2gether-theme";
const CLONE_FOLDER: &str = "target/slop2gether-theme";
const PACKAGE_FOLDER: &str = "packages/theme";
const COPY_FOLDER: &str = "ui/vendor/slop2gether-theme";
const RECORD: &str = "ui/vendor/slop2gether-theme.json";

/// The content of files by their path in the theme package, always with `/`.
type Files = BTreeMap<String, Vec<u8>>;

#[derive(Debug, thiserror::Error)]
pub(crate) enum ThemeError {
    #[error("cannot use {}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
    #[error("the theme does not fit {RECORD}, nothing was changed:\n{}", .0.join("\n"))]
    Selection(Vec<String>),
    #[error("{0} used file(s) differ from the theme, `cargo xtask theme` updates them")]
    Outdated(usize),
}

/// What Meow uses of the theme and where the copy comes from.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    commit: String,
    files: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Change {
    Added(String),
    Changed(String),
    Removed(String),
}

impl fmt::Display for Change {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Added(path) => write!(formatter, "added    {path}"),
            Self::Changed(path) => write!(formatter, "changed  {path}"),
            Self::Removed(path) => write!(formatter, "removed  {path}"),
        }
    }
}

/// Lists the used files that differ from the theme and fails if there are any.
pub(crate) fn check(root: &Path) -> Result<(), Error> {
    match compare_with_theme(root)?.changes.len() {
        0 => Ok(()),
        count => Err(ThemeError::Outdated(count).into()),
    }
}

/// Brings the used files to the state of the theme. Without a difference it writes nothing.
pub(crate) fn update(root: &Path) -> Result<(), Error> {
    let Comparison {
        record,
        files,
        changes,
    } = compare_with_theme(root)?;
    if changes.is_empty() {
        return Ok(());
    }
    write_changes(&root.join(COPY_FOLDER), &files, &changes)?;
    let mut text = serde_json::to_string_pretty(&record).map_err(invalid_record)?;
    text.push('\n');
    let path = root.join(RECORD);
    fs::write(&path, text).map_err(file_error(&path))?;
    if changes.contains(&Change::Changed("package.json".to_owned())) {
        // The lock file repeats parts of the manifest.
        Step::new(
            "ui lock file",
            "npm --prefix ui install --package-lock-only --ignore-scripts --no-audit --no-fund",
        )
        .run(root)?;
    }
    println!("updated {COPY_FOLDER}");
    Ok(())
}

struct Comparison {
    record: Record,
    files: Files,
    changes: Vec<Change>,
}

/// Loads the theme, compares it with the copy and prints the result.
fn compare_with_theme(root: &Path) -> Result<Comparison, Error> {
    let path = root.join(RECORD);
    let text = fs::read_to_string(&path).map_err(file_error(&path))?;
    let recorded: Record = serde_json::from_str(&text).map_err(invalid_record)?;

    let clone = root.join(CLONE_FOLDER);
    if clone.exists() {
        fs::remove_dir_all(&clone).map_err(file_error(&clone))?;
    }
    Step::new("theme", CLONE).run(root)?;
    let commit = Step::new("theme commit", "git rev-parse HEAD").run(&clone)?;
    let commit = commit.trim().to_owned();

    let theme = read_files(&clone.join(PACKAGE_FOLDER))?;
    let files = selection::select(&theme, &recorded.files).map_err(ThemeError::Selection)?;
    let changes = compare(&read_files(&root.join(COPY_FOLDER))?, &files);
    for change in &changes {
        println!("{change}");
    }
    if changes.is_empty() {
        println!("no used file changed up to {commit}");
    } else {
        println!("{REPOSITORY}/compare/{}...{commit}", recorded.commit);
    }
    let record = Record {
        commit,
        files: files.keys().cloned().collect(),
    };
    Ok(Comparison {
        record,
        files,
        changes,
    })
}

fn compare(copy: &Files, theme: &Files) -> Vec<Change> {
    let updated = theme
        .iter()
        .filter_map(|(path, content)| match copy.get(path) {
            None => Some(Change::Added(path.clone())),
            Some(copied) if copied != content => Some(Change::Changed(path.clone())),
            Some(_) => None,
        });
    let removed = copy
        .keys()
        .filter(|path| !theme.contains_key(*path))
        .map(|path| Change::Removed(path.clone()));
    updated.chain(removed).collect()
}

fn write_changes(folder: &Path, files: &Files, changes: &[Change]) -> Result<(), ThemeError> {
    for change in changes {
        match change {
            Change::Added(name) | Change::Changed(name) => {
                let path = folder.join(name);
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(file_error(parent))?;
                }
                if let Some(content) = files.get(name) {
                    fs::write(&path, content).map_err(file_error(&path))?;
                }
            }
            Change::Removed(name) => {
                let path = folder.join(name);
                fs::remove_file(&path).map_err(file_error(&path))?;
            }
        }
    }
    Ok(())
}

fn read_files(folder: &Path) -> Result<Files, ThemeError> {
    let mut files = Files::new();
    let mut open = vec![(folder.to_owned(), String::new())];
    while let Some((path, prefix)) = open.pop() {
        for entry in fs::read_dir(&path).map_err(file_error(&path))? {
            let entry = entry.map_err(file_error(&path))?;
            let path = entry.path();
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if path.is_dir() {
                open.push((path, format!("{name}/")));
            } else {
                files.insert(name, fs::read(&path).map_err(file_error(&path))?);
            }
        }
    }
    Ok(files)
}

fn file_error(path: &Path) -> impl FnOnce(io::Error) -> ThemeError {
    move |source| ThemeError::File {
        path: path.to_owned(),
        source,
    }
}

fn invalid_record(source: serde_json::Error) -> Error {
    Error::Json {
        origin: RECORD.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(entries: &[(&str, &str)]) -> Files {
        entries
            .iter()
            .map(|(path, content)| ((*path).to_owned(), content.as_bytes().to_vec()))
            .collect()
    }

    #[test]
    fn equal_files_are_no_change() {
        let copy = files(&[("base.css", "a"), ("tokens.css", "b")]);
        assert_eq!(compare(&copy, &copy), []);
    }

    #[test]
    fn every_kind_of_difference_is_listed() {
        let copy = files(&[("base.css", "old"), ("same.css", ""), ("unused.css", "")]);
        let theme = files(&[("base.css", "new"), ("new.css", ""), ("same.css", "")]);
        assert_eq!(
            compare(&copy, &theme),
            [
                Change::Changed("base.css".to_owned()),
                Change::Added("new.css".to_owned()),
                Change::Removed("unused.css".to_owned()),
            ]
        );
    }

    #[test]
    fn the_record_matches_the_copy() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let text = fs::read_to_string(root.join(RECORD)).unwrap();
        let record: Record = serde_json::from_str(&text).unwrap();
        let copy = read_files(&root.join(COPY_FOLDER)).unwrap();
        assert_eq!(record.files, copy.keys().cloned().collect::<Vec<_>>());
        assert_eq!(selection::select(&copy, &record.files), Ok(copy));
    }
}
