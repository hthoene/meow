//! What happens to the data of websites in the second storage, one step after the other.

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
};

use meow_core::{Domain, Extent, WebsiteData};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    cookies,
    places::{Place, origins_of},
};

/// Many websites only extend a cookie with every answer. That need not be stored again within this time.
const EXTENSION_SECONDS: f64 = 600.0;

/// Something that the core asked for.
pub(super) struct Exchange {
    pub(super) task: Task,
    pub(super) steps: VecDeque<Step>,
    pub(super) waits_for: Option<Answer>,
}

pub(super) enum Task {
    Read(Reading),
    Replace { kept: Vec<Domain> },
}

pub(super) enum Step {
    /// Creates the storage.
    AllowExtensions,
    OpenWindow,
    /// No page can write anything from now on: closed tabs that still download something, and answers that
    /// are on their way.
    CloseTabs,
    /// Chromium remembers names and passwords that a server asked for itself, and sends them again. It does so
    /// for all websites at once.
    ForgetPasswords,
    Disconnect,
    ListCookies(CookieUse),
    /// Finds out which websites changed at all.
    Compare,
    /// Does something for the developer tools. Failures only matter if it says so.
    Command {
        method: &'static str,
        parameters: Value,
        is_important: bool,
    },
    /// Opens the empty page of an origin and runs a script there.
    Visit {
        origin: String,
        script: Script,
    },
    /// Leaves the last of these pages.
    Leave,
}

/// What happens once all cookies are known.
#[derive(Clone, Copy)]
pub(super) enum CookieUse {
    Read,
    /// Removes everything that belongs to none of the kept websites.
    Clear,
    /// Makes sure of that.
    Check,
}

pub(super) enum Script {
    Read { domain: Domain, is_complete: bool },
    IsEmpty,
    Write(String),
}

/// What the next step needs.
pub(super) enum Answer {
    Extensions,
    Window,
    Tabs,
    Network,
    Message { id: i32, subject: Subject },
}

pub(super) enum Subject {
    Cookies(CookieUse),
    Command {
        is_important: bool,
    },
    /// The page opens after the answer or before.
    Visit {
        origin: String,
        script: Script,
    },
    Script {
        origin: String,
        script: Script,
    },
}

/// What was found so far.
pub(super) struct Reading {
    pub(super) domains: Vec<Domain>,
    pub(super) extent: Extent,
    pub(super) found: BTreeMap<Domain, Content>,
}

/// The data of a website as it is stored.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Content {
    pub(super) cookies: Vec<Value>,
    pub(super) pages: Vec<Page>,
}

/// What an origin stores. The scripts `read.js` and `write.js` know the rest.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Page {
    origin: String,
    items: Vec<(String, String)>,
    databases: Vec<Value>,
    /// How many values the script could not read.
    lost: u64,
}

impl Page {
    /// Stands for an origin whose page does not open.
    pub(super) fn unreadable(origin: &str) -> Self {
        Self {
            origin: origin.to_owned(),
            lost: 1,
            ..Self::default()
        }
    }
}

impl Content {
    /// Tells a change apart without the databases, about which Chromium tells.
    pub(super) fn digest(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        for cookie in &self.cookies {
            for field in ["name", "value", "domain", "path", "partitionKey"] {
                cookie.get(field).map(Value::to_string).hash(&mut hasher);
            }
            let end = cookie.get("expires").and_then(Value::as_f64);
            let end = end.map(|end| (end / EXTENSION_SECONDS).floor().to_bits());
            end.hash(&mut hasher);
        }
        for page in self.pages.iter().filter(|page| !page.items.is_empty()) {
            (&page.origin, &page.items).hash(&mut hasher);
        }
        hasher.finish()
    }

    fn into_data(mut self, domain: Domain) -> Option<WebsiteData> {
        let is_incomplete = self.pages.iter().any(|page| page.lost > 0);
        self.pages
            .retain(|page| !page.items.is_empty() || !page.databases.is_empty());
        Some(WebsiteData {
            domain,
            content: serde_json::to_string(&self).ok()?,
            is_incomplete,
        })
    }
}

impl Exchange {
    fn new(task: Task, steps: impl IntoIterator<Item = Step>) -> Self {
        Self {
            task,
            steps: steps.into_iter().collect(),
            waits_for: None,
        }
    }

    pub(super) fn read(domains: Vec<Domain>, extent: Extent) -> Self {
        let steps = match extent {
            Extent::Changes | Extent::Unsaved => {
                vec![Step::ListCookies(CookieUse::Read), Step::Compare]
            }
            Extent::Everything => vec![
                Step::CloseTabs,
                Step::Disconnect,
                Step::ListCookies(CookieUse::Read),
                Step::Leave,
            ],
        };
        let reading = Reading {
            domains,
            extent,
            found: BTreeMap::new(),
        };
        Self::new(Task::Read(reading), steps)
    }

    /// `is_open` says whether there is a storage already.
    pub(super) fn replace(kept: Vec<Domain>, added: Vec<WebsiteData>, is_open: bool) -> Self {
        let mut steps = Vec::new();
        if !is_open {
            steps.extend([Step::AllowExtensions, Step::OpenWindow]);
            steps.extend(preparations());
        }
        // Chromium can also have a storage that nothing of Meow uses any more.
        steps.extend([
            Step::CloseTabs,
            // A connection can stay signed in without them, so they go first.
            Step::ForgetPasswords,
            Step::Disconnect,
            Step::Leave,
            Step::ListCookies(CookieUse::Clear),
            Step::ListCookies(CookieUse::Check),
        ]);
        for data in added {
            steps.extend(additions(&data));
        }
        steps.push(Step::Leave);
        Self::new(Task::Replace { kept }, steps)
    }

    /// Does this before everything else.
    pub(super) fn insert(&mut self, steps: Vec<Step>) {
        for step in steps.into_iter().rev() {
            self.steps.push_front(step);
        }
    }
}

/// The new window has to confirm these. Otherwise it could open a page before it tells about that.
fn preparations() -> impl Iterator<Item = Step> {
    let commands = [
        ("Page.enable", json!({})),
        ("Network.enable", json!({})),
        ("Network.setBypassServiceWorker", json!({ "bypass": true })),
    ];
    commands
        .into_iter()
        .map(|(method, parameters)| Step::Command {
            method,
            parameters,
            is_important: true,
        })
}

/// The steps that bring back what a website stored.
fn additions(data: &WebsiteData) -> Vec<Step> {
    let content: Content = serde_json::from_str(&data.content).unwrap_or_default();
    let cookies = content.cookies.iter().map(|cookie| Step::Command {
        method: "Network.setCookie",
        parameters: cookies::addition(cookie),
        // Chromium takes back all others.
        is_important: false,
    });
    let mut steps: Vec<_> = cookies.collect();
    for page in content.pages {
        let origin = page.origin.clone();
        if let Ok(stored) = serde_json::to_string(&page) {
            let script = Script::Write(stored);
            steps.push(Step::Visit { origin, script });
        }
    }
    steps
}

impl Reading {
    pub(super) fn add_cookies(&mut self, all: &[Value]) {
        for domain in &self.domains {
            let own = all
                .iter()
                .filter(|cookie| cookies::domain(cookie) == *domain);
            let content = Content {
                cookies: own.cloned().collect(),
                pages: Vec::new(),
            };
            self.found.insert(domain.clone(), content);
        }
    }

    pub(super) fn add_page(&mut self, domain: &Domain, page: Page) {
        if let Some(content) = self.found.get_mut(domain) {
            content.pages.push(page);
        }
    }

    /// Leaves out the websites that are as they were, and starts over with the pages of the others. Returns
    /// which those are.
    pub(super) fn keep_changed(
        &mut self,
        digests: &BTreeMap<Domain, u64>,
        changed: &BTreeSet<String>,
    ) -> Vec<Domain> {
        self.found.retain(|domain, content| {
            let mut origins = content.pages.iter().map(|page| &page.origin);
            digests.get(domain) != Some(&content.digest())
                || origins.any(|origin| changed.contains(origin))
        });
        for content in self.found.values_mut() {
            content.pages.clear();
        }
        self.found.keys().cloned().collect()
    }

    pub(super) fn digests(&self) -> impl Iterator<Item = (Domain, u64)> {
        let found = self.found.iter();
        found.map(|(domain, content)| (domain.clone(), content.digest()))
    }

    pub(super) fn into_data(self) -> Vec<WebsiteData> {
        let found = self.found.into_iter();
        found
            .filter_map(|(domain, content)| content.into_data(domain))
            .collect()
    }
}

/// Reads every page of the websites, with their databases if `is_complete` is set.
pub(super) fn visits(places: &BTreeSet<Place>, domains: &[Domain], is_complete: bool) -> Vec<Step> {
    let origins = origins_of(places, domains).into_iter();
    let visits = origins.map(|(domain, origin)| Step::Visit {
        origin,
        script: Script::Read {
            domain,
            is_complete,
        },
    });
    visits.collect()
}

/// The commands that remove what belongs to none of the kept websites.
pub(super) fn removals(places: &BTreeSet<Place>, all: &[Value], kept: &[Domain]) -> Vec<Step> {
    let cookies = all
        .iter()
        .filter(|cookie| !kept.contains(&cookies::domain(cookie)))
        .map(|cookie| ("Network.deleteCookies", cookies::removal(cookie)));
    let foreign = places.iter().filter(|place| !kept.contains(&place.domain));
    let commands = foreign.map(Place::clear).chain(cookies);
    let commands = commands.chain([("Network.clearBrowserCache", json!({}))]);
    let commands = commands.map(|(method, parameters)| Step::Command {
        method,
        parameters,
        is_important: true,
    });
    commands.collect()
}

/// Looks into every page whose data had to go.
pub(super) fn checks(places: &BTreeSet<Place>, kept: &[Domain]) -> Vec<Step> {
    let foreign = places
        .iter()
        .filter(|place| place.is_page() && !kept.contains(&place.domain));
    let visits = foreign.map(|place| Step::Visit {
        origin: place.origin.clone(),
        script: Script::IsEmpty,
    });
    visits.collect()
}

#[cfg(test)]
mod tests;
