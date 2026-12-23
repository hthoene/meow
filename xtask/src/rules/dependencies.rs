//! Direction of the dependencies between the crates.

use std::path::Path;

use serde_json::Value;

use super::{items, parse, text};
use crate::{error::Error, files::read, runner::Step};

/// Crates that belong to one part of Meow only.
const RESERVED: [(&str, &str); 2] = [
    ("cef", "meow-engine-cef"),
    ("cef-dll-sys", "meow-engine-cef"),
];

/// Crates that are named like modules, but are what modules build on.
const SHARED_BY_MODULES: [&str; 2] = ["meow-module-api", "meow-module-lists"];

pub(super) fn check(root: &Path) -> Result<Vec<String>, Error> {
    let command = "cargo metadata --no-deps --locked --format-version 1";
    let metadata = &parse("cargo metadata", &Step::new("metadata", command).run(root)?)?;
    let mut broken = check_directions(metadata);
    for package in items(&metadata["packages"]) {
        let manifest = read(Path::new(text(&package["manifest_path"])))?;
        if !manifest.contains("[lints]\nworkspace = true") {
            let name = text(&package["name"]);
            broken.push(format!(
                "{name}: Cargo.toml lacks `[lints] workspace = true`"
            ));
        }
    }
    Ok(broken)
}

fn check_directions(metadata: &Value) -> Vec<String> {
    let members: Vec<&str> = items(&metadata["packages"])
        .map(|package| text(&package["name"]))
        .collect();
    let mut broken = Vec::new();
    for package in items(&metadata["packages"]) {
        let from = text(&package["name"]);
        for dependency in items(&package["dependencies"]) {
            let to = text(&dependency["name"]);
            let allowed = if members.contains(&to) {
                may_use(from, to)
            } else {
                RESERVED
                    .iter()
                    .all(|(name, owner)| *name != to || *owner == from)
            };
            if !allowed {
                broken.push(format!("{from} must not depend on {to}"));
            }
        }
    }
    broken
}

/// Whether one crate of the workspace may use another. Unknown crates may use none.
fn may_use(from: &str, to: &str) -> bool {
    match from {
        "meow" => to != "xtask",
        "xtask" => matches!(to, "meow-addon-file" | "meow-updater"),
        "meow-core" => {
            matches!(
                to,
                "meow-addon-file"
                    | "meow-files"
                    | "meow-module-api"
                    | "meow-other-browsers"
                    | "meow-ui-protocol"
            )
        }
        "meow-engine-cef" => matches!(
            to,
            "meow-core" | "meow-files" | "meow-module-api" | "meow-sqlite" | "meow-ui-protocol"
        ),
        "meow-other-browsers" => matches!(to, "meow-sqlite" | "meow-ui-protocol"),
        "meow-platform" => matches!(to, "meow-core" | "meow-module-api" | "meow-ui-protocol"),
        "meow-addon-file" | "meow-addon-runtime" => to == "meow-module-api",
        module if module.starts_with("meow-module-") => {
            let is_module = !SHARED_BY_MODULES.contains(&from);
            match to {
                "meow-module-api" => from != to,
                shared => is_module && SHARED_BY_MODULES.contains(&shared),
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn broken(from: &str, to: &str) -> bool {
        let metadata = json!({ "packages": [
            { "name": from, "dependencies": [{ "name": to }] },
            { "name": "meow-core", "dependencies": [] },
            { "name": "meow-addon-file", "dependencies": [] },
            { "name": "meow-addon-runtime", "dependencies": [] },
            { "name": "meow-module-api", "dependencies": [] },
            { "name": "meow-ui-protocol", "dependencies": [] },
            { "name": "meow-module-history", "dependencies": [] },
            { "name": "meow-module-lists", "dependencies": [] },
        ]});
        !check_directions(&metadata).is_empty()
    }

    #[test]
    fn dependencies_point_towards_the_module_api() {
        assert!(!broken("meow", "meow-core"));
        assert!(!broken("meow-engine-cef", "meow-core"));
        assert!(!broken("meow-addon-runtime", "meow-module-api"));
        assert!(!broken("meow-module-bookmarks", "meow-module-api"));
        assert!(!broken("meow-module-bookmarks", "meow-module-lists"));
        assert!(!broken("meow-module-lists", "meow-module-api"));
        assert!(!broken("meow-core", "meow-addon-file"));
        assert!(broken("meow-core", "meow-addon-runtime"));
        assert!(broken("meow-core", "meow-module-history"));
        assert!(broken("meow-module-api", "meow-core"));
        assert!(broken("meow-module-api", "meow-module-lists"));
        assert!(broken("meow-module-lists", "meow-module-history"));
    }

    #[test]
    fn modules_know_neither_each_other_nor_the_core() {
        assert!(broken("meow-module-bookmarks", "meow-module-history"));
        assert!(broken("meow-module-bookmarks", "meow-core"));
    }

    #[test]
    fn the_core_speaks_the_ui_protocol_but_not_the_other_way_round() {
        assert!(!broken("meow-core", "meow-ui-protocol"));
        assert!(broken("meow-ui-protocol", "meow-core"));
    }

    #[test]
    fn only_the_engine_uses_cef() {
        assert!(!broken("meow-engine-cef", "cef"));
        assert!(broken("meow", "cef"));
        assert!(broken("meow-module-bookmarks", "cef"));
    }
}
