//! Decides which files of the theme belong into the copy.

use std::path::Path;

use super::Files;

/// The listed files and everything they depend on, or a description of every problem.
pub(super) fn select(theme: &Files, listed: &[String]) -> Result<Files, Vec<String>> {
    let mut selected = Files::new();
    let mut problems = Vec::new();
    let mut open: Vec<(String, Option<String>)> =
        listed.iter().map(|path| (path.clone(), None)).collect();
    while let Some((path, user)) = open.pop() {
        if selected.contains_key(&path) {
            continue;
        }
        let Some(content) = theme.get(&path) else {
            problems.push(match user {
                None => format!("{path} was removed or renamed in the theme"),
                Some(user) => format!("{path} does not exist in the theme, but {user} uses it"),
            });
            continue;
        };
        for reference in references(&path, &String::from_utf8_lossy(content)) {
            match resolve(&path, &reference) {
                Some(target) => {
                    open.extend(type_declaration(theme, &target).map(|types| (types, None)));
                    open.push((target, Some(path.clone())));
                }
                None => problems.push(format!("{path} uses {reference} from outside the theme")),
            }
        }
        selected.insert(path, content.clone());
    }
    if problems.is_empty() {
        Ok(selected)
    } else {
        problems.sort();
        problems.dedup();
        Err(problems)
    }
}

/// TypeScript finds the types of a module by its name, so no import mentions them.
fn type_declaration(theme: &Files, module: &str) -> Option<String> {
    let types = format!("{}.d.mts", module.strip_suffix(".mjs")?);
    theme.contains_key(&types).then_some(types)
}

/// What a file loads, as written in it.
fn references(path: &str, content: &str) -> Vec<String> {
    match Path::new(path).extension().and_then(|name| name.to_str()) {
        Some("css") => css_references(content),
        Some("mjs" | "mts" | "js" | "ts") => module_references(content),
        _ => Vec::new(),
    }
}

fn css_references(content: &str) -> Vec<String> {
    let content = without_comments(content);
    let urls = content
        .split("url(")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .map(|url| url.trim().trim_matches(['"', '\'']));
    let imports = content.split("@import").skip(1).filter_map(|rest| {
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|first| "\"'".contains(*first))?;
        rest.split(quote).nth(1)
    });
    urls.chain(imports)
        .filter(|url| !url.starts_with("data:") && !url.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn without_comments(content: &str) -> String {
    let mut parts = content.split("/*");
    let start = parts.next().unwrap_or_default().to_owned();
    parts.fold(start, |text, part| {
        text + part.split_once("*/").map_or("", |(_, rest)| rest)
    })
}

/// Every relative path in quotes counts, which covers all kinds of imports. A package that the theme
/// newly needs is reported by the build of the interface.
fn module_references(content: &str) -> Vec<String> {
    content
        .split(['"', '\'', '`'])
        .filter(|text| text.starts_with("./") || text.starts_with("../"))
        .map(str::to_owned)
        .collect()
}

/// The path in the theme that a reference leads to, or none if it leaves the theme.
fn resolve(from: &str, reference: &str) -> Option<String> {
    let path = reference.split(['?', '#']).next()?;
    if path.starts_with('/') || path.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn select_names(theme: &[(&str, &str)], listed: &[&str]) -> Result<Vec<String>, Vec<String>> {
        let theme = theme
            .iter()
            .map(|(path, content)| ((*path).to_owned(), content.as_bytes().to_vec()))
            .collect();
        let listed: Vec<String> = listed.iter().map(|path| (*path).to_owned()).collect();
        select(&theme, &listed).map(|files| files.into_keys().collect())
    }

    #[test]
    fn unused_files_stay_out() {
        let theme = [("base.css", ""), ("components/table.css", "")];
        assert_eq!(
            select_names(&theme, &["base.css"]),
            Ok(vec!["base.css".to_owned()])
        );
    }

    #[test]
    fn style_sheets_bring_what_they_load() {
        let theme = [
            (
                "components/a.css",
                "/* @import './old.css'; */\n@import './b.css';\n@import url(\"../tokens.css\") layer(x);",
            ),
            (
                "components/b.css",
                "a { mask: url('data:image/svg+xml,x'), url(#id) }",
            ),
            (
                "tokens.css",
                "@font-face { src: url( './fonts/a.woff2?v=1' ) }",
            ),
            ("fonts/a.woff2", "@import './binary.css'"),
        ];
        assert_eq!(
            select_names(&theme, &["components/a.css"]).unwrap(),
            [
                "components/a.css",
                "components/b.css",
                "fonts/a.woff2",
                "tokens.css"
            ]
        );
    }

    #[test]
    fn modules_bring_their_imports_and_types() {
        let theme = [
            (
                "components/a.mjs",
                "import { b } from './b.mjs';\nexport * from \"./c.mjs\";\nimport('../d.mjs');",
            ),
            ("components/b.mjs", "import console from 'node:console';"),
            ("components/b.d.mts", "import type { E } from './e.mjs';"),
            ("components/c.mjs", "import './a.mjs';"),
            ("components/e.mjs", ""),
            ("d.mjs", ""),
        ];
        assert_eq!(
            select_names(&theme, &["components/a.mjs"]).unwrap(),
            [
                "components/a.mjs",
                "components/b.d.mts",
                "components/b.mjs",
                "components/c.mjs",
                "components/e.mjs",
                "d.mjs"
            ]
        );
    }

    #[test]
    fn a_used_file_that_disappears_is_an_error() {
        let theme = [("base.css", "@import './tokens.css';")];
        assert_eq!(
            select_names(&theme, &["base.css", "slider.css"]),
            Err(vec![
                "slider.css was removed or renamed in the theme".to_owned(),
                "tokens.css does not exist in the theme, but base.css uses it".to_owned(),
            ])
        );
    }

    #[test]
    fn files_from_outside_the_theme_are_an_error() {
        for reference in ["../secret.css", "https://example.com/a.css", "/a.css"] {
            let theme = [("base.css", format!("@import '{reference}';"))];
            let theme = theme.each_ref().map(|(path, text)| (*path, text.as_str()));
            assert_eq!(
                select_names(&theme, &["base.css"]),
                Err(vec![format!(
                    "base.css uses {reference} from outside the theme"
                )])
            );
        }
    }
}
