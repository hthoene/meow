//! Meow as the browser that the system opens links with.

use std::{env, path::PathBuf};

use meow_core::{DefaultBrowser, DefaultBrowserService};
use meow_updater::{Installation, Version};
use tracing::warn;

use crate::ICON;

/// The one of the system.
#[derive(Debug)]
pub(crate) struct SystemBrowser;

impl DefaultBrowserService for SystemBrowser {
    fn offer(&self) {
        let running = Version::parse(env!("CARGO_PKG_VERSION"));
        let (Some(installation), Ok(running)) = (installation(), running) else {
            return;
        };
        match installation.offer_browser(&running) {
            Ok(true) => meow_platform::announce_programs(),
            Ok(false) => {}
            Err(error) => warn!(%error, "the system does not know Meow as a browser"),
        }
    }

    fn status(&self) -> DefaultBrowser {
        // The user may look at this before the start has offered it.
        self.offer();
        match meow_platform::is_default_browser() {
            Some(true) => DefaultBrowser::Meow,
            Some(false) => DefaultBrowser::Another,
            None => DefaultBrowser::NotInstalled,
        }
    }

    fn choose(&self) -> DefaultBrowser {
        let [_, icon] = ICON;
        if stable_program()
            .is_some_and(|program| meow_platform::choose_default_browser(&program, icon))
        {
            self.status()
        } else {
            DefaultBrowser::Failed
        }
    }
}

/// The program that starts Meow after updates as well.
pub(crate) fn stable_program() -> Option<PathBuf> {
    let launcher = installation().map(|installation| installation.launcher());
    launcher.or_else(program)
}

fn program() -> Option<PathBuf> {
    env::current_exe().ok()
}

pub(crate) fn installation() -> Option<Installation> {
    Installation::of_browser(&program()?)
}
