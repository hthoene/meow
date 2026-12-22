//! The button in the toolbar that allows or blocks ads on the website of the visible tab.

use meow_module_api::{Context, ErrorKind, Result, tabs::TabId, ui::CommandState};
use meow_module_lists::{Sites, site_of};

use crate::{manifest::TOGGLE_SITE, options::Options, page_messages::host_of};

pub(crate) const BLOCKED: &str = "Ads are blocked. Click to allow them on this website.";
pub(crate) const ALLOWED: &str = "Ads are allowed on this website. Click to block them.";

/// Only websites have the button, so it is hidden everywhere else.
pub(crate) fn hide(context: &Context) -> Result<()> {
    let hidden = CommandState::new().hidden(true);
    context.ui()?.set_command_state(TOGGLE_SITE, hidden)
}

/// Shows in every tab what the settings mean for its website.
pub(crate) fn show_all(context: &Context, options: &Options) -> Result<()> {
    let sites = Sites::new(&options.allowed_sites);
    for tab in context.tabs()?.list(None)? {
        show(context, options, &sites, tab.id, &tab.url)?;
    }
    Ok(())
}

/// Shows it in a tab with this page.
pub(crate) fn show_in(context: &Context, options: &Options, tab: TabId, url: &str) -> Result<()> {
    let sites = Sites::new(&options.allowed_sites);
    show(context, options, &sites, tab, url)
}

fn show(context: &Context, options: &Options, sites: &Sites, tab: TabId, url: &str) -> Result<()> {
    let host = website(url).filter(|_| options.is_active());
    let state = host.map(|host| {
        let (title, icon) = if sites.contains(&host) {
            (ALLOWED, "shield-off")
        } else {
            (BLOCKED, "shield")
        };
        CommandState::new()
            .title(title.to_owned())
            .icon(icon.to_owned())
    });
    match context.ui()?.set_tab_command_state(TOGGLE_SITE, tab, state) {
        // The tab closed in the meantime.
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// The host of a page on a website that can be in the list of allowed ones.
pub(crate) fn website(url: &str) -> Option<String> {
    let is_web = url.starts_with("http://") || url.starts_with("https://");
    let host = host_of(url);
    (is_web && site_of(&host).is_some()).then_some(host)
}
