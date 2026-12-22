//! What a file of a stranger has to fulfil besides the rules for every manifest.

use std::net::Ipv6Addr;

use meow_module_api::{Incompatible, Manifest, UrlPattern};

use crate::FileError;

/// Users decide by these texts, so they have to fit on the screen.
const MAX_NAME: usize = 60;
const MAX_VERSION: usize = 40;
const MAX_DESCRIPTION: usize = 300;

/// Names that Windows does not allow for files, whatever follows after a dot.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];

pub(crate) fn invalid(problem: impl Into<String>) -> FileError {
    FileError::Manifest(Incompatible::Invalid(problem.into()))
}

pub(crate) fn check(manifest: &Manifest, has_file: impl Fn(&str) -> bool) -> Result<(), FileError> {
    if !is_safe_id(&manifest.id) {
        return Err(invalid(format!(
            "the id `{}` cannot be used for an add-on, choose one like `example.notes`",
            manifest.id
        )));
    }
    let mut sites = manifest.sites.iter().map(UrlPattern::as_str);
    if let Some(site) = sites.find(|site| !names_real_host(site)) {
        return Err(invalid(format!(
            "`{}` is no website, write names with other letters as `xn--...`",
            site.escape_debug()
        )));
    }
    check_texts(manifest)?;
    for translation in &manifest.translations {
        check_texts(&manifest.localized(&translation.language))?;
    }
    let shown = &manifest.contributes;
    let pages = shown.pages.iter().map(|page| &page.file);
    let mut used = pages.chain(shown.panels.iter().map(|panel| &panel.file));
    match used.find(|file| !has_file(file)) {
        Some(missing) => Err(invalid(format!("the file `{missing}` is missing"))),
        None => Ok(()),
    }
}

fn check_texts(manifest: &Manifest) -> Result<(), FileError> {
    let texts = [
        ("name", &manifest.name, MAX_NAME),
        ("version", &manifest.version, MAX_VERSION),
        ("author", &manifest.author, MAX_NAME),
        ("description", &manifest.description, MAX_DESCRIPTION),
    ];
    for (what, text, limit) in texts {
        if text.chars().count() > limit {
            return Err(invalid(format!(
                "the {what} is longer than {limit} characters"
            )));
        }
        if text.chars().any(is_deceptive) {
            return Err(invalid(format!("the {what} contains invisible characters")));
        }
    }
    if manifest.name.trim().is_empty() {
        return Err(invalid("a translation of the name is empty"));
    }
    Ok(())
}

/// Whether the host of a pattern can exist. Users see the hosts, so none may consist of other words or of
/// characters that change how the ones beside it look.
fn names_real_host(pattern: &str) -> bool {
    let host = pattern
        .split_once("://")
        .map_or("", |(_, rest)| rest.split('/').next().unwrap_or_default());
    if matches!(host, "" | "*") {
        return true;
    }
    let is_name = |label: &str| {
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"-_".contains(&byte);
        !label.is_empty() && label.bytes().all(allowed)
    };
    let address = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    match address {
        Some(address) => address.parse::<Ipv6Addr>().is_ok(),
        None => host
            .strip_prefix("*.")
            .unwrap_or(host)
            .split('.')
            .all(is_name),
    }
}

/// Characters that can hide a part of a text or change its order, or that look like nothing.
fn is_deceptive(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{ad}' | '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{180b}'..='\u{180f}'
        )
        || matches!(
            character,
            '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{e0000}'..='\u{e0fff}'
        )
        || matches!(character, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}')
        || matches!(character, '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{61c}')
}

/// The id names a folder on every system and the host in the address of pages. A host with a number at
/// the end would be an IP address.
fn is_safe_id(id: &str) -> bool {
    let first = id.split('.').next().unwrap_or_default();
    let last = id.rsplit('.').next().unwrap_or_default();
    let is_device = DEVICES.contains(&first)
        || NUMBERED_DEVICES.iter().any(|device| {
            let number = first.strip_prefix(device);
            number.is_some_and(|number| {
                number.len() == 1 && number.bytes().all(|byte| byte.is_ascii_digit())
            })
        });
    !is_device
        && !id.split('.').any(str::is_empty)
        && last.starts_with(|first: char| first.is_ascii_lowercase())
}

/// Whether a page can ask for this path.
pub(crate) fn is_path(path: &str) -> bool {
    let is_plain =
        |character: char| character.is_ascii_graphic() && !"\\?#%:\"<>".contains(character);
    path.len() <= 200
        && path.chars().all(is_plain)
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}
