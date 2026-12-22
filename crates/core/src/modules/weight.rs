//! Roughly how much memory the values take that modules and Meow exchange.

use std::mem::size_of;

use meow_module_api::{
    Error, Event, UrlPattern,
    network::{FetchRequest, HeaderChange, Rule, RuleAction},
    pages::{PageScript, ScriptRun},
    settings::SettingValue,
    tabs::TabInfo,
    ui::{CommandState, MenuItem},
};

use super::allowance::ENTRY_BYTES;
use crate::PageCommand;

/// The size of the texts and data in a value.
pub(crate) trait Weight {
    fn weight(&self) -> usize;
}

fn lengths<'a>(texts: impl IntoIterator<Item = &'a String>) -> usize {
    let texts = texts.into_iter();
    texts.map(|text| size_of::<String>() + text.len()).sum()
}

fn all<T: Weight>(values: &[T]) -> usize {
    values.iter().map(Weight::weight).sum()
}

impl Weight for [(String, String)] {
    fn weight(&self) -> usize {
        self.iter()
            .map(|(name, value)| lengths([name, value]))
            .sum()
    }
}

impl Weight for SettingValue {
    fn weight(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::List(texts) => lengths(texts),
            _ => 0,
        }
    }
}

impl Weight for FetchRequest {
    fn weight(&self) -> usize {
        self.url.len() + self.method.len() + self.headers.weight() + self.body.len()
    }
}

impl Weight for UrlPattern {
    fn weight(&self) -> usize {
        size_of::<Self>() + self.as_str().len()
    }
}

impl Weight for PageScript {
    fn weight(&self) -> usize {
        let texts = [&self.id, &self.script, &self.style];
        lengths(texts) + all(&self.matches) + all(&self.excludes)
    }
}

impl Weight for PageCommand {
    fn weight(&self) -> usize {
        match self {
            Self::Run { run, .. } => ScriptRun::weight(run),
            Self::InsertStyle { css: text, .. } | Self::Message(text) => text.len(),
            Self::RemoveStyle(_) => 0,
        }
    }
}

impl Weight for ScriptRun {
    fn weight(&self) -> usize {
        self.script.len()
    }
}

impl Weight for CommandState {
    fn weight(&self) -> usize {
        self.badge.len() + lengths(self.title.iter().chain(&self.icon))
    }
}

impl Weight for MenuItem {
    fn weight(&self) -> usize {
        let texts = [&self.title, &self.argument].into_iter().chain(&self.icon);
        size_of::<Self>() + lengths(texts) + all(&self.children)
    }
}

impl Weight for HeaderChange {
    fn weight(&self) -> usize {
        size_of::<Self>()
            + match self {
                Self::Set { name, value } | Self::Append { name, value } => {
                    name.len() + value.len()
                }
                Self::Remove { name } => name.len(),
                _ => 0,
            }
    }
}

/// Meow prepares rules for many comparisons, which takes the address several times.
impl Weight for Rule {
    fn weight(&self) -> usize {
        const PARTS: usize = 4;
        let condition = &self.condition;
        let domains = condition.initiators.iter();
        let texts = domains
            .chain(&condition.excluded_initiators)
            .chain(&condition.methods);
        let stars = condition.url.matches('*').count();
        let address = PARTS * condition.url.len() + stars * size_of::<Vec<u8>>();
        let kinds = condition.kinds.len() + condition.excluded_kinds.len();
        let action = match &self.action {
            RuleAction::Redirect(address) => address.len(),
            RuleAction::RequestHeaders(changes) | RuleAction::ResponseHeaders(changes) => {
                all(changes)
            }
            _ => 0,
        };
        2 * size_of::<Self>() + address + lengths(texts) + kinds + action
    }
}

impl Weight for TabInfo {
    fn weight(&self) -> usize {
        self.url.len() + self.title.len() + lengths(self.favicon.iter().chain(&self.gathered))
    }
}

impl Weight for Error {
    fn weight(&self) -> usize {
        self.message().len()
    }
}

/// Only what others than Meow decide about. The rest is smaller than what every entry counts anyway.
impl Weight for Event {
    fn weight(&self) -> usize {
        match self {
            Self::TabCreated(tab) => tab.weight(),
            Self::TabUpdated(update) => update.tab.weight(),
            Self::NavigationStarted(navigation)
            | Self::NavigationCommitted(navigation)
            | Self::NavigationFinished(navigation)
            | Self::NavigationFailed(navigation) => navigation.url.len() + navigation.title.len(),
            Self::DownloadCreated(download) | Self::DownloadUpdated(download) => {
                download.url.len() + download.mime.len()
            }
            Self::CommandInvoked(command) => {
                let texts = command.argument.iter().chain(&command.page_url);
                let texts = texts.chain(&command.link_url).chain(&command.media_url);
                lengths(texts.chain(&command.selection))
            }
            Self::PageMessage(message) => message.url.len() + message.json.len(),
            Self::SurfaceMessage(message) => message.name.len() + message.json.len(),
            Self::SettingChanged(change) => change.value.weight(),
            Self::FetchFinished(result) => match &result.outcome {
                Ok(answer) => answer.url.len() + answer.headers.weight() + answer.body.len(),
                Err(cause) => cause.weight(),
            },
            Self::ScriptFinished(result) => result
                .outcome
                .as_ref()
                .map_or_else(Weight::weight, String::len),
            _ => 0,
        }
    }
}

const _: () = assert!(size_of::<Event>() <= ENTRY_BYTES);
