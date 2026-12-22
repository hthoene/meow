//! Opens two profiles at the same time and then the first one again. A cookie tells them apart. It has to
//! outlive the restart, like extensions and their data.

use std::path::Path;

use super::{
    SET_COOKIE, SHOW_COOKIE, Start, close, external, supervise, targets, wait, wait_for_end,
};
use crate::{error::Error, files};

const TWO_PROFILES: &str = r#"{ "profiles": [{ "id": 1 }, { "id": 2 }] }"#;

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    files::write(&start.data.join("application.json"), TWO_PROFILES)?;
    let meow = start.meow(&[format!("{address}{SET_COOKIE}"), external::page()])?;
    supervise(meow, |meow| {
        let first = format!("{address}{SET_COOKIE}#meow=1");
        expect(start, &first)?;
        external::store(start.devtools)?;
        close(start.devtools, "url", &external::page())?;
        // Another process hands this over and ends.
        let page = format!("{address}{SHOW_COOKIE}");
        let mut second = start.meow(&["--profile=2".to_owned(), page.clone()])?;
        wait_for_end(&mut second)?;
        let page = format!("{page}#none");
        expect(start, &page)?;
        // The other profile goes on when all windows of the first one are closed.
        close(start.devtools, "url", &first)?;
        wait("the end of the first profile", || {
            (count(start, "meow://ui/index.html") == 1).then_some(())
        })?;
        close(start.devtools, "url", &page)?;
        wait_for_end(meow)
    })?;
    check_shared_files(start.data)?;

    let page = format!("{address}{SHOW_COOKIE}?again");
    // Without the argument it would start with the second one, which was used last.
    let meow = start.meow(&["--profile=1".to_owned(), page.clone(), external::page()])?;
    supervise(meow, |meow| {
        let page = format!("{page}#meow=1");
        expect(start, &page)?;
        external::check_kept(start.devtools)?;
        close(start.devtools, "url", &external::page())?;
        close(start.devtools, "url", &page)?;
        wait_for_end(meow)
    })
}

/// Deleting or locking a profile must leave no trace of the visited websites. An update of Chromium
/// could bring a new file that all profiles share.
fn check_shared_files(folder: &Path) -> Result<(), Error> {
    for name in files::names(folder)? {
        let path = folder.join(&name);
        if name.to_string_lossy().starts_with("profile-") {
            continue;
        }
        if path.is_dir() {
            check_shared_files(&path)?;
        } else if path.is_file() {
            let content = files::read_bytes(&path)?;
            let names = [SET_COOKIE, SHOW_COOKIE].map(str::as_bytes);
            let has = |name: &[u8]| content.windows(name.len()).any(|part| part == name);
            if names.into_iter().any(has) {
                let name = path.display();
                return Err(Error::Smoke(format!("no visited address in {name}")));
            }
        }
    }
    Ok(())
}

fn expect(start: &Start<'_>, address: &str) -> Result<(), Error> {
    wait(address, || (count(start, address) == 1).then_some(()))
}

fn count(start: &Start<'_>, address: &str) -> usize {
    let targets = targets(start.devtools);
    let found = targets.iter().filter(|target| target["url"] == *address);
    found.count()
}
