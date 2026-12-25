//! How a tab got to its page, so that opening the same address again finds it.

use meow_module_api::tabs::Transition;
use url::{Host, Url};

use crate::engine::NavigationStep;

/// An address that is about to open.
pub(crate) struct Wanted {
    exact: String,
    /// The same one with the other of the two web schemes, if both lead to the same page.
    other_scheme: Option<String>,
    is_local: bool,
}

impl Wanted {
    /// None if no tab is recognised by such an address. The engine `upgrades` addresses without HTTPS
    /// at the usual port.
    pub(crate) fn new(address: &str, upgrades: bool) -> Option<Self> {
        let url = Url::parse(address).ok()?;
        let other = match url.scheme() {
            "http" => Some("https"),
            "https" => Some("http"),
            "file" | "chrome" => None,
            _ => return None,
        };
        let is_local = is_local(&url);
        let other = other.filter(|_| upgrades && !is_local && url.port().is_none());
        let other_scheme = other.and_then(|scheme| {
            let mut url = url.clone();
            url.set_scheme(scheme).ok()?;
            Some(String::from(url))
        });
        Some(Self {
            exact: url.into(),
            other_scheme,
            is_local,
        })
    }

    /// Whether this computer serves the page.
    pub(crate) fn is_local(&self) -> bool {
        self.is_local
    }

    pub(crate) fn is(&self, address: &str) -> bool {
        self.exact == address || self.other_scheme.as_deref() == Some(address)
    }
}

fn is_local(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name == "localhost" || name.ends_with(".localhost"),
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

#[derive(Clone, Default)]
pub(crate) struct Route {
    /// The address that led to the page, which may have sent the tab on to another one.
    pub(crate) asked: Option<String>,
    /// The address that loads at the moment, before any redirect.
    requested: Option<String>,
    is_finished: bool,
    /// The page is the answer to a form, so its address alone does not lead to it.
    is_answer: bool,
    typing: Typing,
    stage: Stage,
}

/// Whether the user typed the address.
#[derive(Clone, Copy, Default, PartialEq)]
enum Typing {
    #[default]
    No,
    /// The one that loads next.
    Next,
    Yes,
}

#[derive(Clone, Copy, Default)]
enum Stage {
    #[default]
    Shown,
    Loading,
    /// The new page has replaced the old one, whose address may still be the one of the tab.
    Committed,
}

/// How a tab got to another address.
pub(crate) enum Arrival {
    NewPage,
    /// The page changed it without loading.
    SamePage,
}

impl Route {
    pub(crate) fn new(address: &str) -> Self {
        Self {
            asked: Wanted::new(address, false).map(|wanted| wanted.exact),
            ..Self::default()
        }
    }

    pub(crate) fn follow(&mut self, step: &NavigationStep) {
        self.stage = match step {
            NavigationStep::Started { .. } => Stage::Loading,
            NavigationStep::Committed { .. } => Stage::Committed,
            NavigationStep::Failed { .. } => Stage::Shown,
            NavigationStep::Finished { .. } => self.stage,
        };
        match step {
            NavigationStep::Started {
                address,
                is_redirect: false,
            } => {
                self.requested = Some(address.clone());
                self.typing = match self.typing {
                    Typing::Next => Typing::Yes,
                    _ => Typing::No,
                };
            }
            NavigationStep::Committed {
                address,
                transition,
            } => {
                let requested = self.requested.take();
                if *transition != Transition::Reload {
                    let is_direct = requested.as_ref() == Some(address);
                    self.is_answer = *transition == Transition::Form && is_direct;
                }
                // Before that, the page sent the tab on by itself.
                if self.is_finished || self.asked.is_none() {
                    self.asked = requested;
                }
                self.is_finished = false;
            }
            NavigationStep::Finished { .. } => self.is_finished = true,
            NavigationStep::Started { .. } | NavigationStep::Failed { .. } => {}
        }
    }

    /// Called with each new address. None if it only names what failed to load.
    pub(crate) fn arrive(&mut self) -> Option<Arrival> {
        match self.stage {
            Stage::Loading => None,
            Stage::Committed => {
                self.stage = Stage::Shown;
                Some(Arrival::NewPage)
            }
            Stage::Shown => Some(Arrival::SamePage),
        }
    }

    /// The user typed the address that is about to load.
    pub(crate) fn expect_typed(&mut self) {
        self.typing = Typing::Next;
    }

    /// Whether the user typed the address that led to the page.
    pub(crate) fn is_typed(&self) -> bool {
        self.typing == Typing::Yes
    }

    /// Whether another page is on its way.
    pub(crate) fn is_loading(&self) -> bool {
        matches!(self.stage, Stage::Loading)
    }

    /// The last address that was meant to load.
    pub(crate) fn last(&self) -> Option<&str> {
        self.requested.as_deref().or(self.asked.as_deref())
    }

    /// The page shows something else without loading.
    pub(crate) fn leave(&mut self) {
        if self.is_finished {
            self.asked = None;
        }
    }

    /// Whether a tab with this route and the address `url` shows what is wanted.
    pub(crate) fn leads_to(&self, wanted: &Wanted, url: &str) -> bool {
        !self.is_answer
            && (wanted.is(url) || self.asked.as_deref().is_some_and(|url| wanted.is(url)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(route: &mut Route, requested: &str, shown: &str, transition: Transition) {
        route.follow(&NavigationStep::Started {
            address: requested.to_owned(),
            is_redirect: false,
        });
        route.follow(&NavigationStep::Committed {
            address: shown.to_owned(),
            transition,
        });
    }

    fn finish(route: &mut Route) {
        route.follow(&NavigationStep::Finished { status: Some(200) });
    }

    fn leads(route: &Route, address: &str, url: &str) -> bool {
        route.leads_to(&Wanted::new(address, true).unwrap(), url)
    }

    #[test]
    fn only_the_same_address_leads_to_a_tab() {
        let leads = |address, url| leads(&Route::default(), address, url);
        assert!(leads("https://a.example", "https://a.example/"));
        assert!(leads("HTTP://A.example:80/x", "https://a.example/x"));
        assert!(leads("http://localhost:3000", "http://localhost:3000/"));
        for other in [
            "https://a.example/x",
            "https://a.example/?q=1",
            "https://a.example/#part",
            "https://www.a.example/",
            "https://a.example:8443/",
        ] {
            assert!(!leads("https://a.example/", other), "{other}");
        }
        assert!(!leads("http://localhost/", "https://localhost/"));
        assert!(!leads("http://a.example:81/", "https://a.example:81/"));
        for address in ["about:blank", "data:text/plain,a", "javascript:a", "a b"] {
            assert!(Wanted::new(address, true).is_none());
        }
    }

    #[test]
    fn this_computer_is_known_under_all_of_its_names() {
        let is_local = |address| Wanted::new(address, true).unwrap().is_local();
        assert!(is_local("http://localhost:3000/a"));
        assert!(is_local("http://127.0.0.1/"));
        assert!(is_local("https://[::1]:8443/"));
        assert!(!is_local("http://192.168.0.2/"));
        assert!(!is_local("https://localhost.example/"));
    }

    #[test]
    fn a_redirect_is_remembered_until_the_page_changes() {
        const START: &str = "http://localhost:3000/";
        const PAGE: &str = "http://localhost:3000/board";
        let mut route = Route::new(START);
        load(&mut route, START, PAGE, Transition::Other);
        assert!(leads(&route, START, PAGE));
        // The page itself goes on before it is complete.
        load(
            &mut route,
            PAGE,
            "http://localhost:3000/board/1",
            Transition::Other,
        );
        route.leave();
        assert!(leads(&route, START, PAGE));
        finish(&mut route);
        load(&mut route, START, PAGE, Transition::Reload);
        assert!(leads(&route, START, PAGE));
        finish(&mut route);
        route.leave();
        assert!(!leads(&route, START, PAGE));
        load(
            &mut route,
            "http://localhost:3000/a",
            PAGE,
            Transition::Link,
        );
        assert!(!leads(&route, START, PAGE));
        assert!(leads(&route, "http://localhost:3000/a", PAGE));
    }

    #[test]
    fn the_answer_to_a_form_is_never_found_by_its_address() {
        const PAGE: &str = "https://a.example/order";
        let mut route = Route::new("https://a.example/");
        load(&mut route, PAGE, PAGE, Transition::Form);
        load(&mut route, PAGE, PAGE, Transition::Reload);
        assert!(!leads(&route, PAGE, PAGE));
        // The answer led to a page of its own.
        load(&mut route, "https://a.example/send", PAGE, Transition::Form);
        assert!(leads(&route, PAGE, PAGE));
    }
}
