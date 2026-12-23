//! Installs an add-on and tries what it must not be able to do: connect past the rules for its own page, and
//! run a script on a website that the user did not agree to.

use std::{
    path::Path,
    sync::atomic::{AtomicU8, Ordering},
};

use super::{Start, close, page::evaluate, profiles::target, supervise, wait, wait_for_end};
use crate::{add_on, error::Error, files};

const PAGE: &str = "meow://smoke.add-on/index";
/// Only the page of the website has it, which shows that the test would notice.
const HAS_CONNECTIONS: &str = "typeof RTCPeerConnection === 'function'";
const HAS_NO_CONNECTIONS: &str = "[window, frames[0]].every((page) =>
    !page.RTCPeerConnection && !page.webkitRTCPeerConnection)";
const RUN: &str = "document.title = ''; meow.postMessage('run'); true";
/// The mark that the script of the add-on leaves.
const MARK: &str = "#ran";

/// A page that is on its way until the test wants it to arrive.
pub(super) const HELD: &str = "/held";
static STATE: AtomicU8 = AtomicU8::new(NOT_ASKED);
const NOT_ASKED: u8 = 0;
const ASKED: u8 = 1;
const RELEASED: u8 = 2;

/// Lets the server wait with the answer for [`HELD`].
pub(super) fn hold() {
    if STATE.swap(ASKED, Ordering::Relaxed) == RELEASED {
        return;
    }
    // It only fails after the timeout, and then the test fails as well.
    let _ = wait("the script", || {
        (STATE.load(Ordering::Relaxed) == RELEASED).then_some(())
    });
}

pub(super) fn check(root: &Path, start: &Start<'_>, address: &str) -> Result<(), Error> {
    let data = start.data.join("add-on");
    let installed = data.join("profiles/profile-1/Meow/add-ons");
    files::create_folder(&installed)?;
    let fixture = root.join("xtask/fixtures/add-on");
    add_on::pack(
        &fixture.join("add-on.wasm"),
        &fixture,
        &installed.join("smoke.add-on.meow"),
    )?;
    let start = Start {
        data: &data,
        ..*start
    };
    // The add-on may use the first website, but not the second one, although both are the same server.
    let allowed = format!("{}/allowed", address.replace("127.0.0.1", "localhost"));
    let forbidden = format!("{address}{HELD}");
    let meow = start.meow(&[allowed.clone(), PAGE.to_owned()])?;
    supervise(meow, |meow| {
        let ask = |page: &str, script: &str| {
            // A tab already has the address of a page that is still on its way.
            let arrived = format!("if (location.href === '{page}') {{ {script} }}");
            wait(&format!("{script} in {page}"), || {
                let result = evaluate(start.devtools, &target(&start, page)?, &arrived)?;
                (result == true).then_some(())
            })
        };
        ask(&allowed, HAS_CONNECTIONS)?;
        ask(PAGE, HAS_NO_CONNECTIONS)?;

        ask(PAGE, RUN)?;
        ask(PAGE, "document.title === 'ran'")?;
        let allowed = format!("{allowed}{MARK}");

        // Chromium keeps a script back while the tab is on its way to another page, and runs it there.
        ask(&allowed, &format!("location.href = '{forbidden}'; true"))?;
        wait("the other website", || {
            (STATE.load(Ordering::Relaxed) == ASKED).then_some(())
        })?;
        ask(PAGE, RUN)?;
        ask(PAGE, "document.title === 'asked'")?;
        STATE.store(RELEASED, Ordering::Relaxed);
        ask(PAGE, "document.title === 'refused'")?;
        ask(&forbidden, "location.hash === ''")?;

        close(start.devtools, "url", &forbidden)?;
        close(start.devtools, "url", PAGE)?;
        wait_for_end(meow)
    })
}
