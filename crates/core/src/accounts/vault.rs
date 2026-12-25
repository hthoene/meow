//! What websites stored about the accounts that are not in the second storage at the moment.
//!
//! Every account has a file, encrypted with a key of the profile. The key lies beside them: as it is if the
//! profile has a password, because its files are encrypted anyway, and protected by the system otherwise.
//! All of this happens on a thread of its own, which only runs for profiles with several accounts.

use std::{
    collections::BTreeSet,
    io::{self, ErrorKind},
    sync::mpsc::{Receiver, Sender, channel},
    thread::{self, JoinHandle},
};

use meow_files::{Files, Sealer, SecretKey};
use meow_ui_protocol::AccountId;
use tracing::{error, warn};

use crate::{WebsiteData, secrets::Secrets};

const KEY: &str = "key";
/// How the file of the key begins, which tells how the rest of it is protected.
const AS_IT_IS: u8 = 0;
const BY_THE_SYSTEM: u8 = 1;

pub(crate) enum Request {
    /// Forgets all accounts except for these, and adapts the key if the profile got or lost its password.
    Keep(Vec<AccountId>),
    Load(AccountId),
    /// Replaces what is known about these websites and leaves the others of the account as they are.
    Save(Vec<(AccountId, Vec<WebsiteData>)>),
}

/// Each request leads to one. None and false mean that it failed.
pub(crate) enum Answer {
    Kept(bool),
    Loaded(Option<Vec<WebsiteData>>),
    Saved(bool),
}

pub(crate) struct Vault {
    requests: Option<Sender<(u32, Request)>>,
    answers: Receiver<(u32, Answer)>,
    thread: Option<JoinHandle<()>>,
}

impl Vault {
    /// Calls `wake` after every answer.
    pub(crate) fn open(
        folder: Files,
        secrets: &'static dyn Secrets,
        wake: Box<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (requests, received) = channel();
        let (answer, answers) = channel();
        let mut worker = Worker {
            folder,
            secrets,
            sealer: None,
        };
        let thread = thread::spawn(move || {
            for (number, request) in received {
                if answer.send((number, worker.handle(request))).is_err() {
                    break;
                }
                wake();
            }
        });
        Self {
            requests: Some(requests),
            answers,
            thread: Some(thread),
        }
    }

    /// The answer has the same number.
    pub(crate) fn send(&self, number: u32, request: Request) {
        let requests = self.requests.as_ref();
        if requests.is_none_or(|requests| requests.send((number, request)).is_err()) {
            error!("accounts are no longer saved");
        }
    }

    pub(crate) fn answers(&self) -> Vec<(u32, Answer)> {
        self.answers.try_iter().collect()
    }

    #[cfg(test)]
    pub(crate) fn wait(&self) -> (u32, Answer) {
        self.answers.recv().unwrap()
    }
}

/// Waits until everything is on the disk.
impl Drop for Vault {
    fn drop(&mut self) {
        self.requests = None;
        let ended = self.thread.take().map(JoinHandle::join);
        if ended.is_some_and(|ended| ended.is_err()) {
            error!("the thread for accounts ended early");
        }
    }
}

struct Worker {
    folder: Files,
    secrets: &'static dyn Secrets,
    sealer: Option<Sealer>,
}

impl Worker {
    fn handle(&mut self, request: Request) -> Answer {
        match request {
            Request::Keep(accounts) => {
                let is_done = report(self.keep(&accounts), "remove").is_some();
                if !accounts.is_empty() {
                    report(self.adapt(), "protect");
                }
                Answer::Kept(is_done)
            }
            Request::Load(account) => Answer::Loaded(report(self.load(account), "load")),
            Request::Save(accounts) => {
                let mut saved = accounts.into_iter().map(|(account, data)| {
                    let saved = self.save(account, data);
                    report(saved, "save").is_some()
                });
                // One that fails must not keep the others from being saved.
                Answer::Saved(saved.by_ref().filter(|saved| !saved).count() == 0)
            }
        }
    }

    fn keep(&mut self, accounts: &[AccountId]) -> io::Result<()> {
        if accounts.is_empty() {
            self.sealer = None;
            return match self.folder.remove_folder("") {
                Err(cause) if cause.kind() == ErrorKind::NotFound => Ok(()),
                removed => removed,
            };
        }
        let kept: Vec<_> = accounts.iter().map(|account| file_name(*account)).collect();
        let entries = match self.folder.entries("") {
            Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(()),
            entries => entries?,
        };
        for entry in entries {
            if entry.name != KEY && !kept.contains(&entry.name) {
                self.folder.remove_file(&entry.name)?;
            }
        }
        Ok(())
    }

    /// None is stored yet if there is no file.
    fn load(&mut self, account: AccountId) -> io::Result<Vec<WebsiteData>> {
        let sealed = match self.folder.read(file_name(account)) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            sealed => sealed?,
        };
        let text = self.sealer()?.open(account.0.into(), &sealed)?;
        Ok(serde_json::from_slice(&text)?)
    }

    fn save(&mut self, account: AccountId, new: Vec<WebsiteData>) -> io::Result<()> {
        // What cannot be read must stay as it is.
        let mut all = self.load(account)?;
        all.retain(|known| new.iter().all(|new| new.domain != known.domain));
        all.extend(new);
        let text = zeroize::Zeroizing::new(serde_json::to_vec(&all)?);
        let sealed = self.sealer()?.seal(account.0.into(), &text)?;
        self.replace(&file_name(account), &sealed)
    }

    /// Survives when the power fails, because nothing else can bring a sign-in back.
    fn replace(&self, name: &str, content: &[u8]) -> io::Result<()> {
        self.folder.create_folder("")?;
        let temporary = format!("{name}.tmp");
        self.folder.write_through(&temporary, content)?;
        self.folder.rename(temporary, name)
    }

    fn sealer(&mut self) -> io::Result<&Sealer> {
        let sealer = match self.sealer.take() {
            Some(sealer) => sealer,
            None => Sealer::new(&self.key()?)?,
        };
        Ok(self.sealer.insert(sealer))
    }

    /// Creates one only if there is none. One that does not open now may do so another time.
    fn key(&self) -> io::Result<SecretKey> {
        match self.folder.read(KEY) {
            Ok(stored) => {
                let (key, fits) = self.open_key(&stored)?;
                if !fits {
                    // The old one still works.
                    report(self.store_key(&key), "protect");
                }
                Ok(key)
            }
            Err(cause) if cause.kind() == ErrorKind::NotFound => {
                let key = Sealer::random_key()?;
                self.store_key(&key)?;
                Ok(key)
            }
            Err(cause) => Err(cause),
        }
    }

    /// Also returns whether the key is stored as well as possible.
    fn open_key(&self, stored: &[u8]) -> io::Result<(SecretKey, bool)> {
        let (kind, rest) = stored.split_first().ok_or(ErrorKind::InvalidData)?;
        let mut key = SecretKey::default();
        let mut set = |bytes: &[u8]| {
            let bytes = <&[u8; 32]>::try_from(bytes).map_err(|_| ErrorKind::InvalidData)?;
            key.copy_from_slice(bytes);
            Ok::<_, io::Error>(())
        };
        let fits = match *kind {
            AS_IT_IS => {
                set(rest)?;
                self.has_password()
            }
            BY_THE_SYSTEM => {
                let opened = self.secrets.open(rest)?;
                set(&opened.secret)?;
                !self.has_password() && !opened.is_weak
            }
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        Ok((key, fits))
    }

    fn store_key(&self, key: &SecretKey) -> io::Result<()> {
        let mut stored;
        if self.has_password() {
            stored = zeroize::Zeroizing::new(vec![AS_IT_IS]);
            stored.extend_from_slice(&***key);
        } else {
            stored = zeroize::Zeroizing::new(vec![BY_THE_SYSTEM]);
            stored.extend(self.secrets.protect(&***key)?.bytes);
        }
        self.replace(KEY, &stored)
    }

    fn has_password(&self) -> bool {
        self.folder.encryption().is_some()
    }

    /// Without its password, the profile must not have a key that everyone can read.
    fn adapt(&self) -> io::Result<()> {
        let stored = match self.folder.read(KEY) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(()),
            stored => stored?,
        };
        let is_readable = stored.first() == Some(&AS_IT_IS);
        if is_readable != self.has_password() {
            let (key, _) = self.open_key(&stored)?;
            self.store_key(&key)?;
        }
        Ok(())
    }
}

/// The accounts that have a file in this folder, which need not exist.
pub(super) fn stored_accounts(folder: &Files) -> io::Result<BTreeSet<AccountId>> {
    let entries = match folder.entries("") {
        Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
        entries => entries?,
    };
    let numbers = entries.iter().filter_map(|entry| entry.name.parse().ok());
    Ok(numbers.map(AccountId).collect())
}

fn file_name(account: AccountId) -> String {
    account.0.to_string()
}

fn report<T>(result: io::Result<T>, action: &str) -> Option<T> {
    let result = result.inspect_err(|cause| {
        warn!(kind = ?cause.kind(), action, "cannot access an account");
    });
    result.ok()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{Domain, secrets::TestSecrets};

    const ONE: AccountId = AccountId(2);
    const OTHER: AccountId = AccountId(3);

    fn worker(folder: &tempfile::TempDir) -> Worker {
        Worker {
            folder: Files::readable(folder.path().join("accounts")),
            secrets: &TestSecrets,
            sealer: None,
        }
    }

    fn data(host: &str, content: &str) -> WebsiteData {
        WebsiteData {
            domain: Domain::of_host(host),
            content: content.to_owned(),
            is_incomplete: false,
        }
    }

    #[test]
    fn saving_replaces_only_what_is_new() {
        let folder = tempfile::tempdir().unwrap();
        let mut accounts = worker(&folder);
        assert!(accounts.load(ONE).unwrap().is_empty());
        let old = vec![data("a.example", "token"), data("b.example", "other")];
        accounts.save(ONE, old).unwrap();
        accounts
            .save(ONE, vec![data("a.example", "newer")])
            .unwrap();
        let expected = [data("b.example", "other"), data("a.example", "newer")];
        assert_eq!(worker(&folder).load(ONE).unwrap(), expected);
        assert!(accounts.load(OTHER).unwrap().is_empty());

        let file = |name: &str| folder.path().join("accounts").join(name);
        let stored = fs::read(file("2")).unwrap();
        assert!(!stored.windows(5).any(|part| part == b"other"));
        // The file of one account is worth nothing for another.
        fs::copy(file("2"), file("3")).unwrap();
        assert!(accounts.load(OTHER).is_err());
        assert!(accounts.save(OTHER, Vec::new()).is_err());
    }

    #[test]
    fn a_key_that_does_not_open_stays() {
        let folder = tempfile::tempdir().unwrap();
        let mut accounts = worker(&folder);
        accounts
            .save(ONE, vec![data("a.example", "token")])
            .unwrap();
        let key = folder.path().join("accounts/key");
        let stored = fs::read(&key).unwrap();
        assert_eq!(stored[0], BY_THE_SYSTEM);
        fs::write(&key, [9, 9]).unwrap();
        assert!(worker(&folder).load(ONE).is_err());
        assert!(worker(&folder).save(OTHER, Vec::new()).is_err());
        assert_eq!(fs::read(&key).unwrap(), [9, 9]);
        fs::write(&key, stored).unwrap();
        assert_eq!(worker(&folder).load(ONE).unwrap().len(), 1);
    }

    #[test]
    fn a_readable_key_gets_protected_once_the_password_is_gone() {
        let folder = tempfile::tempdir().unwrap();
        let mut accounts = worker(&folder);
        accounts
            .save(ONE, vec![data("a.example", "token")])
            .unwrap();
        let key = folder.path().join("accounts/key");
        let secret = accounts.open_key(&fs::read(&key).unwrap()).unwrap().0;
        fs::write(&key, [&[AS_IT_IS][..], &secret[..]].concat()).unwrap();
        worker(&folder).adapt().unwrap();
        assert_eq!(fs::read(&key).unwrap()[0], BY_THE_SYSTEM);
        assert_eq!(worker(&folder).load(ONE).unwrap().len(), 1);
    }

    #[test]
    fn removed_accounts_leave_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let mut accounts = worker(&folder);
        for account in [ONE, OTHER] {
            accounts
                .save(account, vec![data("a.example", "x")])
                .unwrap();
        }
        accounts.keep(&[OTHER]).unwrap();
        assert!(accounts.load(ONE).unwrap().is_empty());
        assert_eq!(accounts.load(OTHER).unwrap().len(), 1);
        accounts.keep(&[]).unwrap();
        assert!(!folder.path().join("accounts").exists());
    }
}
