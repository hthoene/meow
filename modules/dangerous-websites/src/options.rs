//! The user's settings in the form the module works with.

use std::time::Duration;

use meow_module_api::{
    Context, navigation::Threat, network::FetchResponse, settings::SettingValue,
};
use meow_module_lists::{Accepted, ListFile, Rejection, check_entries, check_text, hex_digest};

use crate::{
    catalog::{DESTROYLIST, DomainList, HAGEZI_FULL, HAGEZI_MEDIUM, PHISHING_ARMY, Selection},
    domains::Domains,
    manifest,
};

/// How the names of lists begin that the user added.
const CUSTOM: &str = "custom-";

/// A list the user wants to use.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) id: String,
    url: String,
    /// What the warning calls it. Empty for one the user added.
    pub(crate) name: String,
    pub(crate) threat: Threat,
    selection: Selection,
}

impl From<&DomainList> for File {
    fn from(list: &DomainList) -> Self {
        Self {
            id: list.id.to_owned(),
            url: list.url.to_owned(),
            name: list.name.to_owned(),
            threat: list.threat,
            selection: list.selection,
        }
    }
}

impl ListFile for File {
    fn id(&self) -> &str {
        &self.id
    }

    fn address(&self) -> &str {
        &self.url
    }

    fn log_name(&self) -> &str {
        if self.id.starts_with(CUSTOM) {
            "an own list"
        } else {
            &self.id
        }
    }

    /// Only the hashes are kept, the text is several times as large.
    fn accept<'a>(
        &self,
        response: &'a FetchResponse,
        previous: usize,
    ) -> Result<Accepted<'a>, Rejection> {
        let text = check_text(response)?.to_ascii_lowercase();
        let domains = text.lines().filter_map(domain);
        let domains: Domains = domains
            .filter(|domain| self.selection.includes(domain))
            .collect();
        Ok(Accepted {
            entries: check_entries(domains.len(), previous)?,
            content: domains.to_bytes().into(),
        })
    }
}

/// The domain in a line of a list, which may be written like in a `hosts` file: `0.0.0.0 example.com`.
fn domain(line: &str) -> Option<&str> {
    let entry = line.split('#').next()?.split_whitespace().next_back()?;
    let is_known = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
    let is_domain = entry.bytes().all(is_known) && entry.trim_matches('.').contains('.');
    is_domain.then_some(entry)
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Options {
    pub(crate) allowed_sites: Vec<String>,
    pub(crate) continue_for: Option<Duration>,
    pub(crate) update_interval: Duration,
    /// The lists to use, the most precise one first. Empty if the user wants no warnings.
    pub(crate) files: Vec<File>,
}

impl Options {
    pub(crate) fn read(context: &Context) -> Self {
        let hours = value(context, manifest::UPDATE_HOURS)
            .and_then(|value| value.as_integer())
            .and_then(|hours| u64::try_from(hours).ok())
            .unwrap_or(manifest::DEFAULT_UPDATE_HOURS)
            .max(1);
        Self {
            allowed_sites: texts(context, manifest::ALLOWED_SITES),
            continue_for: match text(context, manifest::CONTINUE_FOR).as_str() {
                manifest::TEN_MINUTES => Some(Duration::from_mins(10)),
                manifest::ONE_HOUR => Some(Duration::from_hours(1)),
                _ => None,
            },
            update_interval: Duration::from_hours(hours),
            files: files(context),
        }
    }
}

fn files(context: &Context) -> Vec<File> {
    if !is_on(context, manifest::ENABLED) {
        return Vec::new();
    }
    let mut files = Vec::new();
    if is_on(context, manifest::PHISHING_ARMY) {
        files.push(File::from(&PHISHING_ARMY));
    }
    if is_on(context, manifest::DESTROYLIST) {
        files.push(File::from(&DESTROYLIST));
    }
    match text(context, manifest::HAGEZI).as_str() {
        manifest::OFF => {}
        manifest::MEDIUM => files.push(File::from(&HAGEZI_MEDIUM)),
        _ => files.push(File::from(&HAGEZI_FULL)),
    }
    let custom = texts(context, manifest::CUSTOM_LISTS);
    files.extend(custom.iter().filter_map(|url| custom_file(url)));
    files
}

/// A list the user added. Without encryption anybody on the way could change it.
fn custom_file(url: &str) -> Option<File> {
    let url = url.trim();
    url.starts_with("https://").then(|| File {
        id: format!("{CUSTOM}{}", hex_digest(url.as_bytes())),
        url: url.to_owned(),
        name: String::new(),
        threat: Threat::Harmful,
        selection: Selection::All,
    })
}

fn is_on(context: &Context, key: &str) -> bool {
    value(context, key).is_some_and(|value| value.as_bool() == Some(true))
}

fn text(context: &Context, key: &str) -> String {
    let value = value(context, key);
    let text = value.as_ref().and_then(SettingValue::as_text);
    text.unwrap_or_default().to_owned()
}

fn texts(context: &Context, key: &str) -> Vec<String> {
    match value(context, key) {
        Some(SettingValue::List(texts)) => texts,
        _ => Vec::new(),
    }
}

/// The value of a setting. If Meow cannot read it, the default keeps the protection up.
fn value(context: &Context, key: &str) -> Option<SettingValue> {
    if let Ok(value) = context.settings().and_then(|settings| settings.get(key)) {
        return Some(value);
    }
    let mut declared = context.manifest().contributes.settings.iter();
    declared
        .find(|setting| setting.key == key)
        .map(|setting| setting.kind.default_value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains_are_found_in_the_usual_forms_of_lists() {
        assert_eq!(domain("bad.example"), Some("bad.example"));
        assert_eq!(domain("0.0.0.0 bad.example # new"), Some("bad.example"));
        for line in ["", "# bad.example", "||bad.example^", "localhost", "<html>"] {
            assert_eq!(domain(line), None, "{line}");
        }
    }
}
