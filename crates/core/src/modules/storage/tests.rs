use std::{env, fs, process};

use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        Self(env::temp_dir().join(format!("meow-storage-{name}-{}", process::id())))
    }

    fn open(&self) -> ModuleStorage {
        ModuleStorage::new(Files::readable(self.0.clone()), Allowance::for_add_on())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn set(key: &str, value: &str) -> StorageChange {
    StorageChange::Set {
        key: key.to_owned(),
        value: value.into(),
    }
}

fn keys(storage: &ModuleStorage, scan: &Scan) -> Vec<String> {
    let entries = storage.scan(scan).unwrap();
    entries.into_iter().map(|(key, _)| key).collect()
}

#[test]
fn nothing_is_written_after_the_end() {
    let folder = Folder::new("end");
    let storage = folder.open();
    storage.apply(vec![set("a", "1")]).unwrap();
    storage.close();
    fs::remove_dir_all(&folder.0).unwrap();
    assert!(storage.apply(vec![set("b", "2")]).is_err());
    assert!(storage.directory().is_err());
    assert!(!folder.0.exists());
    fs::create_dir(&folder.0).unwrap();
}

#[test]
fn values_survive_a_restart_and_replaced_files_disappear() {
    let folder = Folder::new("restart");
    let storage = folder.open();
    storage.apply(vec![set("a", "1"), set("b", "2")]).unwrap();
    let remove = StorageChange::Remove {
        key: "b".to_owned(),
    };
    storage.apply(vec![set("a", "3"), remove]).unwrap();

    let storage = folder.open();
    assert_eq!(storage.get("a").unwrap().as_deref(), Some(b"3".as_slice()));
    assert_eq!(storage.get("b").unwrap(), None);
    assert_eq!(fs::read_dir(folder.0.join(VALUES)).unwrap().count(), 1);
}

#[test]
fn a_failed_change_leaves_everything_as_it_was() {
    let folder = Folder::new("failure");
    let storage = folder.open();
    storage.apply(vec![set("a", "1")]).unwrap();
    // The index cannot be replaced while a folder has its name.
    fs::remove_file(folder.0.join(INDEX)).unwrap();
    fs::create_dir_all(folder.0.join(INDEX).join("x")).unwrap();

    storage
        .apply(vec![set("a", "2"), set("b", "2")])
        .unwrap_err();
    assert_eq!(storage.get("a").unwrap().as_deref(), Some(b"1".as_slice()));
    assert_eq!(storage.get("b").unwrap(), None);
}

#[test]
fn an_add_on_cannot_fill_the_disk() {
    const HALF: usize = 30 << 20;
    let folder = Folder::new("full");
    let half = "x".repeat(HALF);
    let storage = folder.open();
    storage.apply(vec![set("a", &half)]).unwrap();
    // Of several values for the same key, only the last one counts.
    let changes = vec![set("a", &half), set("a", &half)];
    storage.apply(changes).unwrap();
    drop(storage);

    let storage = folder.open();
    let cause = storage.apply(vec![set("b", &half)]).unwrap_err();
    assert_eq!(cause.kind(), ErrorKind::LimitExceeded);
    assert_eq!(keys(&storage, &Scan::new()), ["a"]);
    let remove = StorageChange::Remove {
        key: "a".to_owned(),
    };
    storage.apply(vec![remove, set("b", &half)]).unwrap();
    assert_eq!(fs::read_dir(folder.0.join(VALUES)).unwrap().count(), 1);
}

#[test]
fn scans_continue_in_both_directions() {
    let folder = Folder::new("scan");
    let storage = folder.open();
    let entries = ["a/1", "a/2", "a/3", "b/1"].map(|key| set(key, ""));
    storage.apply(entries.into()).unwrap();

    let scan = Scan::new().prefix("a/").limit(2u32);
    assert_eq!(keys(&storage, &scan), ["a/1", "a/2"]);
    let next = scan.clone().after("a/2".to_owned());
    assert_eq!(keys(&storage, &next), ["a/3"]);
    assert_eq!(keys(&storage, &scan.reverse(true)), ["a/3", "a/2"]);
}

#[test]
fn a_module_learns_about_its_first_start_and_updates() {
    let folder = Folder::new("version");
    let storage = folder.open();
    assert_eq!(storage.start_reason("1.0").unwrap(), StartReason::Installed);
    storage.confirm_start("1.0").unwrap();
    assert_eq!(storage.start_reason("1.0").unwrap(), StartReason::Normal);
    let updated = StartReason::Updated {
        from: "1.0".to_owned(),
    };
    assert_eq!(folder.open().start_reason("1.1").unwrap(), updated);
}
