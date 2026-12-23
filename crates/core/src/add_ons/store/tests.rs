use std::{fs, path::PathBuf};

use meow_files::ProtectedFolder;
use serde_json::json;
use tempfile::TempDir;

use super::{super::testing::pack, *};

const ID: &str = "example.notes";

fn install(folder: &TempDir, content: Vec<u8>) -> io::Result<()> {
    let (done, result) = channel();
    let mut store = AddOnStore::new(stored(folder), modules(folder));
    store.install(ID, content, move |result| done.send(result).unwrap());
    result.recv().unwrap()
}

fn add_ons(folder: &TempDir) -> PathBuf {
    folder.path().join("add-ons")
}

fn stored(folder: &TempDir) -> Files {
    Files::readable(add_ons(folder))
}

fn modules(folder: &TempDir) -> Files {
    Files::readable(folder.path().join("modules"))
}

fn versions(folder: &TempDir) -> Vec<(String, bool)> {
    let found = load(&stored(folder), &modules(folder)).into_iter();
    let versions = found.map(|add_on| (add_on.manifest.version, add_on.is_damaged));
    versions.collect()
}

#[test]
fn a_new_version_replaces_the_old_one_or_leaves_it() {
    let folder = tempfile::tempdir().unwrap();
    install(&folder, pack(&json!({}), &[])).unwrap();
    install(&folder, pack(&json!({"version": "2.0"}), &[])).unwrap();
    assert_eq!(versions(&folder), [("2.0".to_owned(), false)]);

    // A folder with the name of the new file stands for a disk that takes nothing more.
    fs::create_dir(add_ons(&folder).join("example.notes.new")).unwrap();
    install(&folder, pack(&json!({"version": "3.0"}), &[])).unwrap_err();
    assert_eq!(versions(&folder), [("2.0".to_owned(), false)]);
}

#[test]
fn the_next_start_finishes_what_a_crash_interrupted() {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("modules").join(ID);
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(add_ons(&folder)).unwrap();
    fs::write(add_ons(&folder).join("example.notes.removed"), "").unwrap();
    fs::write(add_ons(&folder).join("other.new"), "half").unwrap();
    for compiled in ["example.notes.compiled", "other.compiled"] {
        fs::create_dir(add_ons(&folder).join(compiled)).unwrap();
    }

    assert!(versions(&folder).is_empty());
    assert!(!data.exists());
    assert_eq!(fs::read_dir(add_ons(&folder)).unwrap().count(), 0);
}

#[test]
fn an_add_on_that_comes_back_does_not_inherit_its_removal() {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("modules").join(ID);
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(add_ons(&folder)).unwrap();
    fs::write(add_ons(&folder).join("example.notes.removed"), "").unwrap();

    install(&folder, pack(&json!({}), &[])).unwrap();
    assert!(!data.exists());
    fs::create_dir_all(&data).unwrap();
    assert_eq!(versions(&folder).len(), 1);
    assert!(data.exists());
}

#[test]
fn a_damaged_file_stays_visible_under_its_name() {
    let folder = tempfile::tempdir().unwrap();
    install(&folder, b"nothing".to_vec()).unwrap();
    let found = load(&stored(&folder), &modules(&folder));
    assert!(found[0].is_damaged && found[0].manifest.id == ID);

    // Nobody can pass off one add-on as another by renaming its file.
    install(&folder, pack(&json!({"id": "other"}), &[])).unwrap();
    assert!(load(&stored(&folder), &modules(&folder))[0].is_damaged);
}

#[test]
fn compiled_code_tells_nothing_about_a_protected_profile() {
    let folder = tempfile::tempdir().unwrap();
    install(&folder, pack(&json!({}), &[])).unwrap();
    let readable = &load(&stored(&folder), &modules(&folder))[0];
    let compiled = add_ons(&folder).join("example.notes.compiled");
    assert_eq!(readable.file.compiled(), Some(compiled));

    let protected = ["readable", "protected"].map(|name| folder.path().join(name));
    let [readable, protected] = protected;
    let files = ProtectedFolder::new(readable, protected);
    let files = files.create("correct horse").unwrap();
    replace(&files, ID, &pack(&json!({}), &[])).unwrap();
    files.create_folder("example.notes.compiled").unwrap();
    let found = &load(&files, &files.folder("modules"))[0];
    assert!(!found.is_damaged);
    assert_eq!(found.file.compiled(), None);
    assert!(!files.exists("example.notes.compiled"));
}
