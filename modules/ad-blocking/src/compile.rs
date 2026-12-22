//! Turns filter lists into the compact form that requests are matched against.

use std::{borrow::Cow, time::Duration};

use adblock::{Engine, FilterSet, engine::RegexDiscardPolicy, lists::ParseOptions};
use meow_module_api::{Error, ErrorKind, Result, storage::Storage};

use crate::{
    catalog,
    options::{FileKind, Options},
    resources::{TRUSTED, resources},
    store,
};

/// Compiling a regular expression takes far longer than checking a request, so they are kept for a while.
const KEEP_EXPRESSIONS: RegexDiscardPolicy = RegexDiscardPolicy {
    cleanup_interval: Duration::from_mins(5),
    discard_unused_time: Duration::from_mins(30),
};

/// Compiles all stored lists.
pub(crate) fn compile(storage: &dyn Storage, options: &Options) -> Result<Engine> {
    let mut rules = FilterSet::new(false);
    for file in &options.files {
        let FileKind::Rules { trusted } = file.kind else {
            continue;
        };
        if let Some(text) = store::content(storage, &file.id)? {
            let mut parsing = ParseOptions::default();
            if trusted {
                parsing.permissions = TRUSTED;
            }
            rules.add_filter_list(applicable(&text).into_owned(), parsing);
        }
    }
    rules.add_filter_list(options.custom_rules.join("\n"), ParseOptions::default());
    let mut engine = Engine::new_with_filter_set(rules);
    prepare(&mut engine, storage, options)?;
    Ok(engine)
}

/// Reads rules that were compiled before.
pub(crate) fn load(storage: &dyn Storage, options: &Options, compiled: &[u8]) -> Result<Engine> {
    let mut engine = Engine::default();
    engine
        .deserialize(compiled)
        .map_err(|error| Error::new(ErrorKind::Other, error.to_string()))?;
    prepare(&mut engine, storage, options)?;
    Ok(engine)
}

fn prepare(engine: &mut Engine, storage: &dyn Storage, options: &Options) -> Result<()> {
    let read = |pinned: &catalog::PinnedFile| {
        let used = options.files.iter().any(|file| file.id == pinned.id);
        if used {
            store::content(storage, pinned.id)
        } else {
            Ok(None)
        }
    };
    let page_scripts = read(&catalog::PAGE_SCRIPTS)?;
    let replacements = read(&catalog::REPLACEMENTS)?;
    engine.use_resources(resources(page_scripts.as_deref(), replacements.as_deref()));
    engine.set_regex_discard_policy(KEEP_EXPRESSIONS);
    Ok(())
}

/// Leaves out the parts of a list that are meant for other browsers.
///
/// Lists mark them with `!#if <condition>`, `!#else` and `!#endif`, which the rule engine takes for comments.
fn applicable(text: &str) -> Cow<'_, str> {
    if !text.contains("!#if") {
        return Cow::Borrowed(text);
    }
    let mut result = String::with_capacity(text.len());
    let mut conditions: Vec<bool> = Vec::new();
    for line in text.lines() {
        if let Some(condition) = line.strip_prefix("!#if ") {
            conditions.push(holds(condition));
        } else if line.starts_with("!#else") {
            if let Some(condition) = conditions.last_mut() {
                *condition = !*condition;
            }
        } else if line.starts_with("!#endif") {
            conditions.pop();
        } else if conditions.iter().all(|condition| *condition) {
            result.push_str(line);
            result.push('\n');
        }
    }
    Cow::Owned(result)
}

/// Evaluates a condition such as `env_chromium && !env_mobile`.
fn holds(condition: &str) -> bool {
    let is_met = |name: &str| {
        let name = name.trim();
        match name.strip_prefix('!') {
            Some(name) => !is_true(name.trim()),
            None => is_true(name),
        }
    };
    condition.split("||").any(|all| all.split("&&").all(is_met))
}

fn is_true(name: &str) -> bool {
    matches!(
        name,
        "true" | "ext_ublock" | "env_chromium" | "cap_user_stylesheet"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_for_other_browsers_are_left_out() {
        let list = "a\n!#if env_firefox\nb\n!#if env_chromium\nc\n!#endif\n!#else\nd\n!#endif\ne\n";

        assert_eq!(applicable(list), "a\nd\ne\n");
        assert_eq!(applicable("a\n! b\n"), "a\n! b\n");
    }

    #[test]
    fn conditions_can_be_combined() {
        assert!(holds("env_chromium && !env_mobile"));
        assert!(holds("env_firefox || env_chromium"));
        assert!(!holds("env_chromium && cap_html_filtering"));
        assert!(!holds("invented_later"));
    }
}
