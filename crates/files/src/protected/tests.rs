use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use super::*;

const PASSWORD: &str = "right";

struct Profile {
    folder: tempfile::TempDir,
    protected: ProtectedFolder,
}

impl Profile {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let readable = folder.path().join("profiles/profile-1");
        let protected = ProtectedFolder::new(readable, folder.path().join("protected/profile-1"));
        Self { folder, protected }
    }

    fn readable(&self) -> Files {
        Files::readable(self.protected.readable.clone())
    }

    fn fill(&self) {
        fill(&self.readable());
    }

    /// Everything that is on the disk, including the names.
    fn everything(&self) -> Vec<u8> {
        let files = Files::readable(self.folder.path().to_owned());
        let mut found = Vec::new();
        collect(&files, Path::new(""), &mut found);
        found
            .iter()
            .flat_map(|(path, content)| [path.as_bytes(), content].concat())
            .collect()
    }
}

fn fill(files: &Files) {
    files.create_folder("Network/empty").unwrap();
    files.write("History", &b"visited".repeat(3000)).unwrap();
    files.write("Network/Cookies", b"secret").unwrap();
    files.write("nothing", b"").unwrap();
}

fn collect(files: &Files, folder: &Path, found: &mut Vec<(String, Vec<u8>)>) {
    for entry in files.entries(folder).unwrap() {
        let path = folder.join(&entry.name);
        let content = if entry.is_folder {
            collect(files, &path, found);
            Vec::new()
        } else {
            files.read(&path).unwrap()
        };
        found.push((path.display().to_string(), content));
    }
    found.sort();
}

fn contents(files: &Files) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    collect(files, Path::new(""), &mut found);
    found
}

fn has(content: &[u8], text: &str) -> bool {
    content
        .windows(text.len())
        .any(|part| part == text.as_bytes())
}

#[test]
fn a_profile_can_be_protected_and_become_readable_again() {
    let profile = Profile::new();
    profile.fill();
    let expected = contents(&profile.readable());
    let progress = Progress::default();

    profile.protected.protect(PASSWORD, &progress).unwrap();
    assert_eq!(progress.percent(), 100);
    let everything = profile.everything();
    for text in ["visited", "secret", "History", "Cookies"] {
        assert!(!has(&everything, text), "{text}");
    }
    // Whoever does not know about the password cannot write anything there.
    assert!(profile.readable().create_folder("Network").is_err());

    let wrong = profile.protected.unlock("wrong");
    assert!(matches!(wrong, Err(PasswordError::Wrong)));
    let files = profile.protected.unlock(PASSWORD).unwrap();
    assert_eq!(contents(&files), expected);
    files
        .folder("Network")
        .write("Cookies", b"changed")
        .unwrap();
    assert!(!has(&profile.everything(), "changed"));

    drop(files);
    let wrong = profile.protected.unprotect("wrong", &progress);
    assert!(matches!(wrong, Err(PasswordError::Wrong)));
    profile.protected.unprotect(PASSWORD, &progress).unwrap();
    assert!(!profile.protected.exists());
    assert_eq!(
        profile.readable().read("Network/Cookies").unwrap(),
        b"changed"
    );
    assert_eq!(contents(&profile.readable()).len(), expected.len());
    assert_eq!(
        fs::read_dir(profile.folder.path().join("protected"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn a_new_password_replaces_the_old_one() {
    let profile = Profile::new();
    fill(&profile.protected.create(PASSWORD).unwrap());
    let wrong = profile.protected.change_password("wrong", "new");
    assert!(matches!(wrong, Err(PasswordError::Wrong)));
    profile.protected.change_password(PASSWORD, "new").unwrap();
    assert!(profile.protected.unlock(PASSWORD).is_err());
    let files = profile.protected.unlock("new").unwrap();
    assert_eq!(files.read("Network/Cookies").unwrap(), b"secret");
}

/// What a crash left behind, and whether the profile is protected then.
type Step = (fn(&ProtectedFolder), bool);

/// After every step of each change.
const CRASHES: [Step; 8] = [
    // The readable profile was moved away.
    (|_| {}, false),
    // The encrypted one is incomplete.
    (
        |profile| {
            profile.block_readable().unwrap();
            drop(begin(&profile.new_folder(), PASSWORD).unwrap());
        },
        false,
    ),
    // The encrypted one counts, but the readable one is still there.
    (
        |profile| {
            profile.block_readable().unwrap();
            fill(&begin(&profile.protected, PASSWORD).unwrap());
        },
        true,
    ),
    // The encrypted one was moved away.
    (
        |profile| {
            profile.block_readable().unwrap();
            fs::remove_dir_all(profile.waiting_folder()).unwrap();
            fill(&begin(&profile.old_folder(), PASSWORD).unwrap());
        },
        true,
    ),
    // The readable one is incomplete.
    (
        |profile| {
            profile.block_readable().unwrap();
            fs::remove_dir_all(profile.waiting_folder()).unwrap();
            fill(&begin(&profile.old_folder(), PASSWORD).unwrap());
            fs::create_dir(profile.new_folder()).unwrap();
        },
        true,
    ),
    // The readable one counts, but the encrypted one is still there.
    (
        |profile| {
            profile.block_readable().unwrap();
            fill(&begin(&profile.old_folder(), PASSWORD).unwrap());
        },
        false,
    ),
    // The readable one is in its place, and a part of the encrypted one is still there.
    (
        |profile| {
            fs::rename(profile.waiting_folder(), &profile.readable).unwrap();
            fill(&begin(&profile.old_folder(), PASSWORD).unwrap());
            fs::remove_file(profile.old_folder().join(KEY)).unwrap();
        },
        false,
    ),
    // The same, and it already got a password again when the next crash came.
    (
        |profile| {
            fs::rename(profile.waiting_folder(), &profile.readable).unwrap();
            fill(&begin(&profile.old_folder(), PASSWORD).unwrap());
            profile.protect(PASSWORD, &Progress::default()).unwrap();
        },
        true,
    ),
];

#[test]
fn a_crash_at_any_point_loses_nothing() {
    for (index, (step, is_protected)) in CRASHES.into_iter().enumerate() {
        let profile = Profile::new();
        let folder = &profile.protected;
        profile.fill();
        create_parent(&folder.protected).unwrap();
        fs::rename(&folder.readable, folder.waiting_folder()).unwrap();
        step(folder);
        folder.recover().unwrap();
        assert_eq!(folder.exists(), is_protected, "{index}");
        let files = if is_protected {
            assert!(!has(&profile.everything(), "secret"));
            profile.protected.unlock(PASSWORD).unwrap()
        } else {
            profile.readable()
        };
        assert_eq!(files.read("Network/Cookies").unwrap(), b"secret", "{index}");
        let folders = fs::read_dir(profile.folder.path().join("protected")).unwrap();
        assert_eq!(folders.count(), usize::from(is_protected), "{index}");
    }
}

/// Files that nobody forces to the disk can be damaged after a power loss.
#[test]
fn damaged_files_do_not_keep_a_profile_encrypted() {
    let profile = Profile::new();
    let files = profile.protected.create(PASSWORD).unwrap();
    fill(&files);
    let damage = |name: &str, position: usize| {
        let path = files.path(name).unwrap();
        let mut content = fs::read(&path).unwrap();
        content[position] ^= 1;
        fs::write(path, content).unwrap();
    };
    // In the first block, and in the header.
    damage("History", 100);
    damage("Network/Cookies", 0);

    let progress = Progress::default();
    profile.protected.unprotect(PASSWORD, &progress).unwrap();
    let mut expected = b"visited".repeat(3000);
    expected[..4096].fill(0);
    assert_eq!(profile.readable().read("History").unwrap(), expected);
    assert!(!profile.readable().exists("Network/Cookies"));
    assert!(profile.readable().exists("nothing"));
}

#[test]
fn a_file_grows_at_its_end() {
    let (readable, encrypted) = (Profile::new(), Profile::new());
    let encrypted = encrypted.protected.create(PASSWORD).unwrap();
    readable.readable().create_folder("").unwrap();
    for files in [readable.readable(), encrypted] {
        files.append("list", b"one").unwrap();
        files.append("list", &b"two".repeat(3000)).unwrap();
        files.append("list", b"end").unwrap();
        let expected = [b"one".as_slice(), &b"two".repeat(3000), b"end"].concat();
        assert_eq!(files.read("list").unwrap(), expected);
    }
}

/// Chromium can do that after a profile was closed.
#[test]
fn a_profile_returns_although_someone_creates_a_folder_in_its_place() {
    let profile = Profile::new();
    fill(&profile.protected.create(PASSWORD).unwrap());
    let late = profile.protected.readable.join("Network/late");
    let is_over = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            while !is_over.load(Relaxed) {
                // Fails as long as a file is in the way.
                if fs::create_dir_all(&late).is_ok() {
                    while !profile.protected.readable.is_file() && !is_over.load(Relaxed) {
                        thread::yield_now();
                    }
                }
            }
        });
        let progress = Progress::default();
        let results: Vec<_> = (0..6)
            .map(|_| {
                let readable = profile.protected.unprotect(PASSWORD, &progress);
                let protected = profile.protected.protect(PASSWORD, &progress);
                readable.is_ok() && protected.is_ok()
            })
            .collect();
        is_over.store(true, Relaxed);
        assert!(results.iter().all(|worked| *worked), "{results:?}");
    });
    let files = profile.protected.unlock(PASSWORD).unwrap();
    assert_eq!(files.read("Network/Cookies").unwrap(), b"secret");
}
