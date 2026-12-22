//! Page scripts and replacement files in the form the rule engine expects.

use std::collections::HashSet;

use adblock::resources::{MimeType, PermissionMask, Resource, ResourceType};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::Deserialize;

/// What only trusted lists may use: scripts that change cookies, storage or responses.
pub(crate) const TRUSTED: PermissionMask = PermissionMask::from_bits(1);

/// Names that uBlock filters use for scripts `AdGuard` only knows by another name.
const FURTHER_NAMES: [(&str, &[&str]); 4] = [
    ("prevent-bab", &["nobab"]),
    ("trusted-replace-fetch-response", &["trusted-rpfr"]),
    (
        "trusted-replace-node-text",
        &["rpnt", "trusted-rpnt", "replace-node-text"],
    ),
    ("trusted-set-constant", &["trusted-set"]),
];

#[derive(Deserialize)]
struct PageScripts {
    scriptlets: Vec<PageScript>,
}

#[derive(Deserialize)]
struct PageScript {
    names: Vec<String>,
    /// A function with the parameters `source` and `args`.
    scriptlet: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Replacement {
    title: String,
    #[serde(default)]
    aliases: Vec<String>,
    /// MIME type, followed by `;base64` if the content is encoded.
    content_type: String,
    content: String,
}

/// Reads both files. What is missing or unreadable is left out, and rules that need it do nothing.
pub(crate) fn resources(page_scripts: Option<&str>, replacements: Option<&str>) -> Vec<Resource> {
    let mut names = Names::default();
    let scripts = page_scripts
        .and_then(|json| serde_json::from_str::<PageScripts>(json).ok())
        .map_or_else(Vec::new, |file| file.scriptlets);
    let replacements = replacements
        .and_then(|json| serde_json::from_str::<Vec<Replacement>>(json).ok())
        .unwrap_or_default();
    let mut resources = Vec::with_capacity(scripts.len() + replacements.len());
    for (index, script) in scripts.iter().enumerate() {
        resources.extend(page_script(index, script, &mut names));
    }
    for replacement in replacements {
        resources.extend(replacement_file(replacement, &mut names));
    }
    resources
}

fn page_script(index: usize, script: &PageScript, names: &mut Names) -> Option<Resource> {
    let first = script.names.first()?.clone();
    let further = FURTHER_NAMES
        .iter()
        .find(|(name, _)| *name == first)
        .map_or(&[][..], |(_, further)| further);
    let all = script
        .names
        .iter()
        .map(String::as_str)
        .chain(further.iter().copied());
    // The rule engine appends the extension to the names in rules.
    let (name, aliases) = names.claim(all.map(|name| {
        let name = own_name(name);
        format!("{}.js", name.strip_suffix(".js").unwrap_or(name))
    }))?;
    let quoted = serde_json::to_string(&first).ok()?;
    // The engine calls the function with the arguments of the rule.
    let code = format!(
        "function meowPageScript{index}(...args) {{\n({})({{ name: {quoted}, args, engine: 'meow', verbose: false }}, args);\n}}",
        script.scriptlet
    );
    Some(Resource {
        name,
        aliases,
        kind: ResourceType::Mime(MimeType::ApplicationJavascript),
        content: BASE64_STANDARD.encode(code),
        dependencies: Vec::new(),
        permission: if first.starts_with("trusted-") {
            TRUSTED
        } else {
            PermissionMask::default()
        },
    })
}

fn replacement_file(file: Replacement, names: &mut Names) -> Option<Resource> {
    let all = std::iter::once(&file.title).chain(&file.aliases);
    let (name, aliases) = names.claim(all.map(|name| own_name(name).to_owned()))?;
    let (mime, content) = match file.content_type.strip_suffix(";base64") {
        Some(mime) => (mime, file.content),
        None => (
            file.content_type.as_str(),
            BASE64_STANDARD.encode(file.content),
        ),
    };
    Some(Resource {
        name,
        aliases,
        kind: ResourceType::Mime(MimeType::from(mime)),
        content,
        dependencies: Vec::new(),
        permission: PermissionMask::default(),
    })
}

/// `AdGuard` marks names from other blockers with a prefix that rules do not have.
fn own_name(name: &str) -> &str {
    name.strip_prefix("ubo-")
        .or_else(|| name.strip_prefix("abp-"))
        .unwrap_or(name)
}

/// The rule engine drops a whole resource if one of its names is taken.
#[derive(Default)]
struct Names(HashSet<String>);

impl Names {
    fn claim(&mut self, names: impl Iterator<Item = String>) -> Option<(String, Vec<String>)> {
        let mut free = names.filter(|name| self.0.insert(name.clone()));
        let first = free.next()?;
        Some((first, free.collect()))
    }
}

#[cfg(test)]
mod tests {
    use adblock::{Engine, FilterSet, lists::ParseOptions, request::Request};

    use super::*;

    const PAGE_SCRIPTS: &str = r#"{ "scriptlets": [
        { "names": ["set-constant", "ubo-set.js"], "scriptlet": "function a(source, args) {}" },
        { "names": ["trusted-set-constant"], "scriptlet": "function b(source, args) {}" }
    ] }"#;
    const REPLACEMENTS: &str = r#"[
        { "title": "noopjs", "aliases": ["ubo-noop.js"], "contentType": "application/javascript;base64", "content": "MQ==" },
        { "title": "plain", "contentType": "text/plain", "content": "text" }
    ]"#;

    fn engine(rules: &str, permissions: PermissionMask) -> Engine {
        let mut set = FilterSet::new(false);
        let options = ParseOptions {
            permissions,
            ..ParseOptions::default()
        };
        set.add_filter_list(rules.to_owned(), options);
        let mut engine = Engine::new_with_filter_set(set);
        engine.use_resources(resources(Some(PAGE_SCRIPTS), Some(REPLACEMENTS)));
        engine
    }

    fn script(rules: &str, permissions: PermissionMask) -> String {
        let engine = engine(rules, permissions);
        engine
            .url_cosmetic_resources("https://a.example/")
            .injected_script
    }

    #[test]
    fn rules_find_page_scripts_by_every_name() {
        let untrusted = PermissionMask::default();
        for name in ["set-constant", "set", "set.js"] {
            let script = script(&format!("a.example##+js({name}, x, true)"), untrusted);

            assert!(
                script.contains("meowPageScript0(\"x\", \"true\")"),
                "{name}"
            );
            assert!(script.contains("function a(source, args) {}"), "{name}");
        }
    }

    #[test]
    fn powerful_page_scripts_need_a_trusted_list() {
        let rule = "a.example##+js(trusted-set, x, 1)";

        assert_eq!(script(rule, PermissionMask::default()), "");
        assert!(script(rule, TRUSTED).contains("meowPageScript1(\"x\", \"1\")"));
    }

    #[test]
    fn blocked_files_are_replaced() {
        let rules = "||x.example^$script,redirect=noop.js\n||y.example^$redirect=plain";
        let engine = engine(rules, PermissionMask::default());
        let replacement = |url: &str| {
            let request = Request::new(url, "https://a.example/", "script", "GET").unwrap();
            engine.check_network_request(&request).redirect
        };

        assert_eq!(
            replacement("https://x.example/a.js").as_deref(),
            Some("data:application/javascript;base64,MQ==")
        );
        assert_eq!(
            replacement("https://y.example/a").as_deref(),
            Some("data:text/plain;base64,dGV4dA==")
        );
    }

    #[test]
    fn unreadable_files_are_ignored() {
        assert!(resources(Some("{"), Some("<html>")).is_empty());
        assert!(resources(None, None).is_empty());
    }
}
