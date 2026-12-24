//! Creates a profile with a password, uses it, and opens it again with a wrong and with the right one.
//! Everything that a website and an extension stored has to be there, but nothing of it may be readable
//! on the disk. Then the password is removed and given again while the profile is open, and the locked
//! profile is deleted.
//!
//! `engine-cef/src/redirect.rs` replaces the calls of Chromium for that. This is what tells whether an
//! update of Chromium still works with it.

use std::{
    fs::File,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{
    SET_COOKIE, SHOW_COOKIE, Start, close, external,
    page::evaluate,
    profiles::{EMPTY, check_absent, expect, send, target, wait_for_windows},
    supervise, wait, wait_for_end,
};
use crate::{error::Error, files};

const QUESTION: &str = "meow://ui/profile-choice.html";
const PASSWORD: &str = "smoke test";
/// Part of every address in the profile, and of everything that its page stores.
const SECRET: &str = "protected-secret";

/// Stores the secret in all the ways that a website has. The large one becomes a file of its own that
/// Chromium hands over to the process of the page.
const STORE: &str = "(async () => {
    localStorage.setItem('kept', SECRET);
    // Chromium replaces its list of these for the second one.
    await caches.open('first');
    await (await caches.open('kept')).put('/kept', new Response(SECRET));
    const root = await navigator.storage.getDirectory();
    const file = await (await root.getFileHandle('kept', { create: true })).createWritable();
    await file.write(SECRET);
    await file.close();
    const values = await open();
    const blob = new Blob([SECRET.repeat(100000)]);
    const change = values.transaction('kept', 'readwrite');
    change.objectStore('kept').put(blob, 'kept');
    // The request succeeds before the file is written. A page that closes in between loses the change.
    await new Promise((resolve, reject) => {
        change.oncomplete = resolve;
        change.onabort = () => reject(change.error);
    });
    values.close();
    return true;
})()";

const IS_KEPT: &str = "(async () => {
    const cached = await (await caches.open('kept')).match('/kept');
    const root = await navigator.storage.getDirectory();
    const file = await (await root.getFileHandle('kept')).getFile();
    const values = await open();
    const blob = await answer(values.transaction('kept').objectStore('kept').get('kept'));
    values.close();
    const found = [localStorage.getItem('kept'), await cached.text(), await file.text()];
    return found.every((text) => text === SECRET)
        && (await blob.text()) === SECRET.repeat(100000);
})()";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    if cfg!(target_os = "macos") {
        // Meow refuses passwords there.
        return Ok(());
    }
    let _entry = external::Entry::create(start.root, start.data)?;
    try_loop(start, address)?;
    let sets = format!("{address}{SET_COOKIE}?{SECRET}");
    let shows = format!("{address}{SHOW_COOKIE}?{SECRET}");
    let id = create(start, address, &sets)?;
    let profile = Profile {
        start,
        id,
        page: format!("{shows}#meow=1"),
        shows,
    };
    profile.check_locked()?;
    profile.open_again()?;
    profile.check_locked()?;
    profile.unprotect()?;
    profile.protect()?;
    profile.check_locked()?;
    profile.delete()
}

/// Returns the number of the new profile.
fn create(start: &Start<'_>, address: &str, sets: &str) -> Result<u32, Error> {
    let first = format!("{address}/before");
    let meow = start.meow(&["--profile=1".to_owned(), first.clone()])?;
    let mut id = 0;
    supervise(meow, |meow| {
        expect(start, &first)?;
        send(
            start,
            &json!({ "type": "createProfile", "look": { "name": "Protected" }, "password": PASSWORD }),
        )?;
        wait_for_windows(start, 2)?;
        id = find(start.data)?;
        hand_over(start, id, sets)?;
        let page = format!("{sets}#meow=1");
        expect(start, &page)?;
        close(start.devtools, "url", &first)?;
        wait_for_windows(start, 1)?;
        external::check(start.devtools)?;
        hand_over(start, id, &external::page())?;
        external::store(start.devtools)?;
        run(start, &page, STORE)?;
        if !cfg!(windows) {
            // Windows does not let anyone read all files that Chromium uses.
            check_absent(start.data, &[SECRET], |_| true)?;
        }
        close(start.devtools, "url", &external::page())?;
        close(start.devtools, "url", EMPTY)?;
        close(start.devtools, "url", &page)?;
        wait_for_end(meow)
    })?;
    Ok(id)
}

/// The number of the only profile with a password.
fn find(data: &Path) -> Result<u32, Error> {
    let names = files::names(&data.join("protected"))?;
    let mut numbers = names
        .iter()
        .filter_map(|name| name.to_str()?.strip_prefix("profile-")?.parse().ok());
    let number = numbers.next();
    number.ok_or_else(|| Error::Smoke("a profile with a password".to_owned()))
}

/// Another process hands the address over and ends.
fn hand_over(start: &Start<'_>, id: u32, address: &str) -> Result<(), Error> {
    let mut second = start.meow(&[format!("--profile={id}"), address.to_owned()])?;
    wait_for_end(&mut second)
}

/// Runs a script that uses the storage of the page, until it returns true.
fn run(start: &Start<'_>, page: &str, script: &str) -> Result<(), Error> {
    let script = format!(
        "{{ const SECRET = '{SECRET}';
            const answer = (request) => new Promise((resolve, reject) => {{
                request.onsuccess = () => resolve(request.result);
                request.onerror = () => reject(request.error);
            }});
            const open = () => {{
                const request = indexedDB.open('kept');
                request.onupgradeneeded = () => request.result.createObjectStore('kept');
                return answer(request);
            }};
            {script} }}"
    );
    wait("the storage of a page in a profile with a password", || {
        let page = target(start, page)?;
        (evaluate(start.devtools, &page, &script)? == true).then_some(())
    })
}

struct Profile<'a> {
    start: &'a Start<'a>,
    id: u32,
    /// The address that opens in it.
    shows: String,
    /// What becomes of it, because it shows the cookie.
    page: String,
}

impl Profile<'_> {
    fn folder(&self) -> PathBuf {
        let name = format!("profile-{}", self.id);
        self.start.data.join("profiles").join(name)
    }

    fn argument(&self) -> String {
        format!("--profile={}", self.id)
    }

    /// Nothing is readable, and calls that nobody leads to the encrypted files have to fail.
    fn check_locked(&self) -> Result<(), Error> {
        if !self.folder().is_file() {
            return Err(Error::Smoke("no folder with readable data".to_owned()));
        }
        // Windows keeps files locked for a moment after their process has ended.
        wait("files that nobody uses any more", || {
            let result = check_absent(self.start.data, &[SECRET], |_| true);
            (!matches!(result, Err(Error::File { .. }))).then_some(result)
        })?
    }

    fn open_again(&self) -> Result<(), Error> {
        let start = self.start;
        let meow = start.meow(&[self.argument(), self.shows.clone(), external::page()])?;
        supervise(meow, |meow| {
            self.answer("wrong")?;
            wait("the refusal of a wrong password", || {
                self.ask("globalThis.steps.at(-1)?.problem === 'wrong'")
            })?;
            if target(start, &self.page).is_some() {
                return Err(Error::Smoke("no page after a wrong password".to_owned()));
            }
            self.answer(PASSWORD)?;
            expect(start, &self.page)?;
            run(start, &self.page, IS_KEPT)?;
            external::check_kept(start.devtools)?;
            close(start.devtools, "url", &external::page())?;
            close(start.devtools, "url", &self.page)?;
            wait_for_end(meow)
        })
    }

    /// Answers the question for the password, and notes what its window shows from then on.
    fn answer(&self, password: &str) -> Result<(), Error> {
        let command = json!({ "type": "unlockProfile", "id": self.id, "password": password });
        let command = Value::from(command.to_string());
        let script = format!(
            "{{ const {{ meow }} = window;
                if (meow.onmessage && !globalThis.steps) {{
                    globalThis.steps = [];
                    const show = meow.onmessage;
                    meow.onmessage = (message) => {{
                        globalThis.steps.push(JSON.parse(message).choice?.step);
                        show(message);
                    }};
                }}
                if (globalThis.steps) meow.send({command});
                Boolean(globalThis.steps) }}"
        );
        wait("the question for a password", || self.ask(&script))
    }

    /// Whether the window with the question fulfils a condition.
    fn ask(&self, condition: &str) -> Option<()> {
        let question = target(self.start, QUESTION)?;
        (evaluate(self.start.devtools, &question, condition)? == true).then_some(())
    }

    /// Removes the password while the profile is open. Chromium has to let go of all files for that.
    fn unprotect(&self) -> Result<(), Error> {
        let start = self.start;
        let meow = start.meow(&[self.argument(), self.shows.clone()])?;
        supervise(meow, |meow| {
            self.answer(PASSWORD)?;
            expect(start, &self.page)?;
            let command = json!({ "type": "unprotectProfile", "id": self.id, "current": PASSWORD });
            send(start, &command)?;
            wait("a profile without a password", || {
                self.folder().is_dir().then_some(())
            })?;
            self.check_returned()?;
            wait_for_end(meow)
        })
    }

    /// Chromium starts with the profile now and never lets go of it, so Meow restarts for the password.
    fn protect(&self) -> Result<(), Error> {
        let start = self.start;
        let meow = start.meow(&[self.argument(), self.shows.clone()])?;
        supervise(meow, |meow| {
            expect(start, &self.page)?;
            let command = json!({ "type": "protectProfile", "id": self.id, "password": PASSWORD });
            send(start, &command)?;
            wait_for_end(meow)
        })?;
        wait("a profile with a password", || {
            self.folder().is_file().then_some(())
        })?;
        self.check_returned()?;
        // The second Meow is no child of this process.
        let lock = start.data.join("in-use");
        wait("the end of the restarted Meow", || {
            File::open(&lock).ok()?.try_lock().ok()
        })
    }

    /// The profile opens again on its own, with everything that was there before.
    fn check_returned(&self) -> Result<(), Error> {
        expect(self.start, &self.page)?;
        run(self.start, &self.page, IS_KEPT)?;
        close(self.start.devtools, "url", &self.page)
    }

    fn delete(&self) -> Result<(), Error> {
        let start = self.start;
        let meow = start.meow(&["--profile=1".to_owned()])?;
        supervise(meow, |meow| {
            wait_for_windows(start, 1)?;
            send(start, &json!({ "type": "deleteProfile", "id": self.id }))?;
            close(start.devtools, "url", EMPTY)?;
            wait_for_end(meow)
        })?;
        let is_left = !files::names(&start.data.join("protected"))?.is_empty();
        if is_left || self.folder().exists() {
            return Err(Error::Smoke("no data of a deleted profile".to_owned()));
        }
        Ok(())
    }
}

/// Temporary: switches the extension off in one new profile after the other.
fn try_loop(start: &Start<'_>, address: &str) -> Result<(), Error> {
    use std::{
        env, thread,
        time::{Duration, Instant},
    };
    let seconds = env::var("TRY_SECONDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(60);
    if env::var("TRY_BUSY").is_ok_and(|busy| busy == "1") {
        for _ in 0..2 {
            thread::spawn(|| {
                loop {
                    std::hint::black_box(0);
                }
            });
        }
    }
    let mut last = format!("{address}/round-1");
    let mut meow = start.meow(&["--profile=1".to_owned(), last.clone()])?;
    expect(start, &last)?;
    let begin = Instant::now();
    let (mut id, mut hangs) = (1, 0);
    while begin.elapsed() < Duration::from_secs(seconds) && hangs < 2 {
        id += 1;
        let profile =
            json!({ "type": "createProfile", "look": { "name": "Try" }, "password": PASSWORD });
        send(start, &profile)?;
        wait_for_windows(start, 2)?;
        let page = format!("{address}/round-{id}");
        hand_over(start, id, &page)?;
        expect(start, &page)?;
        close(start.devtools, "url", EMPTY)?;
        close(start.devtools, "url", &last)?;
        last = page;
        wait_for_windows(start, 1)?;
        if let Err(cause) = external::check(start.devtools) {
            hangs += 1;
            println!("TRY cause {cause}");
            external::describe(start.devtools, &external::is_shown());
            println!("TRY failed in round {id}");
        }
    }
    println!("TRY rounds {} hangs {hangs}", id - 1);
    drop(meow.kill());
    drop(meow.wait());
    Err(Error::Smoke("only a try".to_owned()))
}
