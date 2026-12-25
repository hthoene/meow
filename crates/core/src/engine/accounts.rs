use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{ProfileId, TabId, WindowId, website::domain_of};

/// Where the pages of a tab keep what they remember.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    /// Together with everything else of the profile.
    Profile,
    /// In the second storage, see [`AccountStorage`].
    Accounts,
}

/// Keeps a second storage beside that of a profile, in which websites know the user by another account. The
/// extensions of the profile work there as well. It belongs to an [`Engine`](crate::Engine), exists only while
/// something needs it, and leaves nothing on the disk.
///
/// The engine does one thing after the other. A new request takes the place of one that is not answered yet.
pub trait AccountStorage {
    /// Whether this works on the current system.
    fn can_separate_accounts(&self) -> bool;
    /// Ends the page of a tab at once and forgets the tab, which stays in the bar.
    /// [`TabEvent::Unloaded`](crate::TabEvent::Unloaded) follows.
    fn unload_tab(&self, tab: TabId);
    /// Reads what the second storage knows about these websites.
    /// [`ProfileEvent::AccountsRead`](crate::ProfileEvent::AccountsRead) follows.
    fn read_accounts(&self, profile: ProfileId, websites: Vec<Domain>, extent: Extent);
    /// Removes everything from the second storage except for what belongs to the websites in `kept`, and then
    /// adds `added`. No page of the others may be open.
    /// [`ProfileEvent::AccountsReplaced`](crate::ProfileEvent::AccountsReplaced) follows.
    fn replace_accounts(&self, profile: ProfileId, kept: Vec<Domain>, added: Vec<WebsiteData>);
    /// Gives up the second storage. No tab may use it any more.
    fn drop_accounts(&self, profile: ProfileId);
    /// Hides the page of a window whose active tab has none.
    fn show_nothing(&self, window: WindowId);
}

/// How much [`AccountStorage::read_accounts`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extent {
    /// Pages may be open, and only websites count that changed since they were read last.
    Changes,
    /// The same, but nothing counts as read before, because it could not be stored.
    Unsaved,
    /// Everything, and nothing that is still on its way can arrive afterwards. No page of these websites may
    /// be open.
    Everything,
}

/// The domain that a website registered, or the host if there is none. It stands for all subdomains. `Debug`
/// hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Domain(String);

impl Domain {
    /// None for everything that is no website.
    pub fn of(address: &str) -> Option<Self> {
        domain_of(address).map(Self)
    }

    /// The same for the host that a cookie names, which can start with a dot.
    pub fn of_host(host: &str) -> Self {
        let host = host.trim_start_matches('.');
        Self::of(&format!("https://{host}/")).unwrap_or_else(|| Self(host.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Domain {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Domain(..)")
    }
}

/// What a website stored about one account.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteData {
    pub domain: Domain,
    /// Only the engine understands it.
    pub content: String,
    /// Whether something is missing that the engine cannot read, such as keys that never leave the browser.
    pub is_incomplete: bool,
}

impl fmt::Debug for WebsiteData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("WebsiteData(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_domain_stands_for_all_hosts_of_a_website() {
        let domain = |address| Domain::of(address).map(|domain| domain.0);
        let expected = Some("example.co.uk".to_owned());
        assert_eq!(domain("https://a.b.example.co.uk:8443/x"), expected);
        assert_eq!(domain("http://example.co.uk/"), expected);
        assert_eq!(domain("https://10.0.0.1/"), Some("10.0.0.1".to_owned()));
        assert_eq!(
            domain("http://localhost:3000/"),
            Some("localhost".to_owned())
        );
        for other in ["meow://settings/", "about:blank", "file:///a", ""] {
            assert_eq!(domain(other), None);
        }
        assert_eq!(Domain::of_host(".a.example.org").0, "example.org");
    }
}
