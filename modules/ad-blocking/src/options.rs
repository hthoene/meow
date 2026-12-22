//! The user's settings in the form the module works with.

use std::time::Duration;

use meow_module_api::{Context, settings::SettingValue};

use crate::{
    catalog::{self, FilterList, LISTS, PinnedFile, Purpose},
    check::hex_digest,
    manifest,
};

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
        id: format!("custom-{}", hex_digest(url.as_bytes())),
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
