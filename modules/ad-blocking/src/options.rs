//! The user's settings in the form the module works with.

use std::time::Duration;

use meow_module_api::{Context, network::FetchResponse, settings::SettingValue};
use meow_module_lists::{
    Accepted, ListFile, Rejection, check_entries, check_pinned, check_text, hex_digest,
};

use crate::{
    catalog::{self, FilterList, LISTS, PinnedFile, Purpose},
    manifest,
};

/// How the names of lists begin that the user added.
const CUSTOM: &str = "custom-";

/// How a file is checked and used.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    /// A filter list. Rules of trusted lists may use powerful scripts.
    Rules { trusted: bool },
    /// Exactly the content with this digest.
    Pinned { sha256: &'static str },
}

/// A file the module needs.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) id: String,
    pub(crate) url: String,
    pub(crate) kind: FileKind,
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

    fn is_pinned(&self) -> bool {
        matches!(self.kind, FileKind::Pinned { .. })
    }

    fn accept<'a>(
        &self,
        response: &'a FetchResponse,
        previous: usize,
    ) -> Result<Accepted<'a>, Rejection> {
        let entries = match self.kind {
            FileKind::Rules { .. } => {
                check_entries(rules(check_text(response)?).count(), previous)?
            }
            FileKind::Pinned { sha256 } => check_pinned(response, sha256).map(|()| 0)?,
        };
        Ok(Accepted {
            content: response.body.as_slice().into(),
            entries,
        })
    }
}

fn rules(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(['!', '[']))
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Options {
    pub(crate) hide_elements: bool,
    pub(crate) allowed_sites: Vec<String>,
    pub(crate) custom_rules: Vec<String>,
    pub(crate) update_interval: Duration,
    /// Everything to keep up to date, empty if nothing is blocked.
    pub(crate) files: Vec<File>,
}

impl Options {
    pub(crate) fn read(context: &Context) -> Self {
        let hours = value(context, manifest::UPDATE_HOURS)
            .and_then(|value| value.as_integer())
            .and_then(|hours| u64::try_from(hours).ok())
            .unwrap_or(24)
            .max(1);
        Self {
            hide_elements: is_on(context, manifest::HIDE_ELEMENTS),
            allowed_sites: texts(context, manifest::ALLOWED_SITES),
            custom_rules: texts(context, manifest::CUSTOM_RULES),
            update_interval: Duration::from_secs(hours * 3600),
            files: files(context),
        }
    }

    /// Whether there is anything to block with.
    pub(crate) fn is_active(&self) -> bool {
        !self.files.is_empty()
    }
}

fn files(context: &Context) -> Vec<File> {
    if !is_on(context, manifest::ENABLED) {
        return Vec::new();
    }
    let ads = is_on(context, manifest::BLOCK_ADS);
    let trackers = is_on(context, manifest::BLOCK_TRACKERS);
    let is_used = |list: &&FilterList| {
        let wanted = match list.purpose {
            Purpose::Ads => ads,
            Purpose::Trackers => trackers,
            Purpose::Support => ads || trackers,
            Purpose::Extra => true,
        };
        wanted && is_on(context, list.key)
    };
    let sources = LISTS.iter().filter(is_used).flat_map(|list| list.sources);
    let mut files: Vec<_> = sources
        .map(|source| File {
            id: source.id.to_owned(),
            url: source.url.to_owned(),
            kind: FileKind::Rules {
                trusted: source.trusted,
            },
        })
        .collect();
    if ads || trackers {
        let custom = texts(context, manifest::CUSTOM_LISTS);
        files.extend(custom.iter().filter_map(|url| custom_file(url)));
        // Own rules work without any list. The replacements make sure that there is a file then.
        files.push(pinned(&catalog::REPLACEMENTS));
    }
    if !files.is_empty() && is_on(context, manifest::PAGE_SCRIPTS) {
        files.push(pinned(&catalog::PAGE_SCRIPTS));
    }
    files
}

/// A list the user added. Without encryption anybody on the way could change its rules.
fn custom_file(url: &str) -> Option<File> {
    let url = url.trim();
    url.starts_with("https://").then(|| File {
        id: format!("{CUSTOM}{}", hex_digest(url.as_bytes())),
        url: url.to_owned(),
        kind: FileKind::Rules { trusted: false },
    })
}

fn pinned(file: &PinnedFile) -> File {
    File {
        id: file.id.to_owned(),
        url: file.url.to_owned(),
        kind: FileKind::Pinned {
            sha256: file.sha256,
        },
    }
}

fn is_on(context: &Context, key: &str) -> bool {
    value(context, key).is_some_and(|value| value.as_bool() == Some(true))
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
    fn comments_are_no_rules() {
        let list = File {
            id: "list".to_owned(),
            url: String::new(),
            kind: FileKind::Rules { trusted: false },
        };
        let count = |body: &str| {
            let response = FetchResponse::new(200u16).body(body);
            list.accept(&response, 0).map(|accepted| accepted.entries)
        };

        let text = "[Adblock Plus 2.0]\n! Title: A\n||ads.example^\n\n##.ad\n";
        assert_eq!(count(text), Ok(2));
        assert_eq!(count("! Title: empty\n"), Err(Rejection::NotAList));
    }
}
