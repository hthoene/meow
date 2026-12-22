//! Versions and licenses of the npm packages.

use std::path::Path;

use serde_json::Value;

use super::{entries, parse, text};
use crate::{error::Error, files::read};

/// The licenses that `deny.toml` allows for crates, as far as npm packages use them.
const LICENSES: [&str; 7] = [
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "MIT",
    "OFL-1.1",
];

pub(super) fn check(root: &Path) -> Result<Vec<String>, Error> {
    let load = |path: &str| parse(path, &read(&root.join(path))?);
    let mut broken = check_versions(&load("ui/package.json")?);
    broken.extend(check_licenses(&load("ui/package-lock.json")?));
    Ok(broken)
}

fn check_versions(manifest: &Value) -> Vec<String> {
    ["dependencies", "devDependencies"]
        .iter()
        .flat_map(|kind| entries(&manifest[*kind]))
        .filter(|(_, version)| !is_exact(text(version)))
        .map(|(name, version)| format!("ui/package.json: {name} {version} is not an exact version"))
        .collect()
}

fn is_exact(version: &str) -> bool {
    version.starts_with("file:vendor/")
        || version.split('.').count() >= 3
            && version.starts_with(|first: char| first.is_ascii_digit())
            && !version.contains([' ', '|', 'x', '*'])
}

/// Checks what ships with Meow. Development tools never reach the user.
fn check_licenses(lock: &Value) -> Vec<String> {
    entries(&lock["packages"])
        .filter(|(path, package)| !path.is_empty() && package["dev"] != true)
        .filter(|(_, package)| package["link"] != true)
        .filter(|(_, package)| !LICENSES.contains(&text(&package["license"])))
        .map(|(path, package)| format!("{path}: license {} is not allowed", package["license"]))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn versions_are_exact() {
        for version in ["1.2.3", "1.2.3-beta.1", "file:vendor/theme"] {
            assert!(is_exact(version), "{version}");
        }
        for version in ["^1.2.3", "~1.2.3", "1.x", "*", "latest", "1.2.3 || 2.0.0"] {
            assert!(!is_exact(version), "{version}");
        }
    }

    #[test]
    fn shipped_packages_need_an_allowed_license() {
        let lock = json!({ "packages": {
            "": {},
            "node_modules/tool": { "dev": true, "license": "GPL-3.0" },
            "node_modules/good": { "license": "MIT" },
            "node_modules/bad": { "license": "GPL-3.0" },
            "node_modules/unknown": {},
        }});
        assert_eq!(check_licenses(&lock).len(), 2);
    }
}
