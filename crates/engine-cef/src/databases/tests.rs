use std::fs;

use tempfile::TempDir;

use super::*;

/// Written by SQLite 3 with a list of tables that needs several pages.
const DATABASE: &[u8] = include_bytes!("fixture.db");
const OLD: i32 = 156;
const NEW: i32 = 160;

fn database(readable_from: &str) -> Vec<u8> {
    let mut content = DATABASE.to_vec();
    let name = b"last_compatible_version";
    let position = content
        .windows(name.len() + 3)
        .position(|part| part.starts_with(name) && part.ends_with(b"160"))
        .unwrap()
        + name.len();
    content[position..position + 3].copy_from_slice(readable_from.as_bytes());
    content
}

struct Setup {
    root: TempDir,
}

impl Setup {
    /// A profile that the old version used.
    fn new() -> Self {
        let setup = Self {
            root: tempfile::tempdir().unwrap(),
        };
        setup.start(OLD);
        fs::create_dir_all(setup.profile().join("Network")).unwrap();
        setup.write("Web Data", &database("160"));
        setup.write("Network/Cookies", &database("160"));
        setup
    }

    fn profile(&self) -> PathBuf {
        self.root.path().join("profile-1")
    }

    fn files(&self) -> Files {
        Files::readable(self.profile())
    }

    fn start(&self, chromium: i32) {
        let data = self.profile();
        let files = self.files();
        let own = files.folder("Meow");
        try_protect(&EngineFolders { data, files, own }, chromium).unwrap();
    }

    fn write(&self, file: &str, content: &[u8]) {
        fs::write(self.profile().join(file), content).unwrap();
    }

    fn holds(&self, file: &str, content: &[u8]) -> bool {
        fs::read(self.profile().join(file)).unwrap() == content
    }
}

#[test]
fn reads_the_version_of_a_database() {
    let setup = Setup::new();
    let schema = Schema::read(&setup.files(), Path::new("Web Data"));
    let expected = Schema {
        version: 161,
        readable_from: 160,
    };
    assert_eq!(schema, Some(expected));
}

#[test]
fn an_older_version_gets_back_only_what_it_cannot_read() {
    let setup = Setup::new();
    setup.start(NEW);
    let (too_new, readable) = (database("162"), database("159"));
    setup.write("Web Data", &too_new);
    setup.write("Web Data-journal", b"of the new version");
    setup.write("Network/Cookies", &readable);
    setup.start(OLD);
    assert!(setup.holds("Web Data", &database("160")));
    assert!(!setup.profile().join("Web Data-journal").exists());
    assert!(setup.holds("Network/Cookies", &readable));
}

#[test]
fn further_starts_of_the_new_version_keep_the_copy() {
    let setup = Setup::new();
    setup.start(NEW);
    setup.write("Web Data", &database("162"));
    setup.start(NEW);
    setup.start(OLD);
    assert!(setup.holds("Web Data", &database("160")));
}

#[test]
fn a_copy_forgets_the_visited_pages_but_not_what_the_user_saved() {
    let setup = Setup::new();
    setup.write("History", &database("160"));
    setup.start(NEW);
    let own = setup.files().folder("Meow");
    let copy = own.folder(COPY);
    assert!(copy.exists("History") && copy.exists("Network/Cookies"));
    forget_visited(&own).unwrap();
    assert!(!copy.exists("History") && !copy.exists("Network/Cookies"));
    assert!(copy.exists("Web Data"));
}
