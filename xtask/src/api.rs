//! Keeps the module interface compatible with what was released, see COMPATIBILITY.md of module-api.
//!
//! `cargo semver-checks` knows most breaking changes, but neither changed types nor, for traits whose
//! methods return a type alias, new required methods. Both are compared here as well.

mod record;

use std::{collections::HashSet, fs, path::Path};

use serde_json::Value;

pub(crate) use record::record;

use crate::{error::Error, runner::Step};

const CRATE: &str = "crates/module-api";
const RELEASES: &str = "crates/module-api/compat";
const WORK: &str = "target/api-check";
const DOCUMENTATION: &str = "doc/meow_module_api.json";

pub(crate) fn check(root: &Path) -> Result<(), Error> {
    let version = newest_release(root)?;
    let released = root.join(WORK).join("released");
    unpack(root, &version, &released)?;
    // Each has its own build folder. In a shared one Cargo would take the output of one for the other's.
    let released = document(
        root,
        "target/api-check/released",
        "target/api-check/released-build",
    )?;
    let current = document(root, CRATE, "target/api-check/current-build")?;

    let mut broken = changed_items(&released, &current)?;
    broken.extend(new_duties(&load(root, &released)?, &load(root, &current)?));
    if !broken.is_empty() {
        return Err(Error::Incompatible(broken));
    }
    // The version number is ignored on purpose: no version may break the interface.
    Step::new(
        "semver",
        "cargo semver-checks --release-type minor --color never",
    )
    .arg("--baseline-rustdoc")
    .arg(released)
    .arg("--current-rustdoc")
    .arg(current)
    .run(root)
    .map(drop)
}

/// The version that was recorded last, such as `1.0`.
fn newest_release(root: &Path) -> Result<String, Error> {
    let folder = root.join(RELEASES);
    let read = |source| Error::File {
        path: folder.clone(),
        source,
    };
    let entries = fs::read_dir(&folder).map_err(read)?;
    let names = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
    let version = |name: String| {
        let (major, minor) = name.split_once('.')?;
        Some((major.parse::<u32>().ok()?, minor.parse::<u32>().ok()?, name))
    };
    let newest = names.filter_map(version).max();
    newest
        .map(|(.., name)| name)
        .ok_or(Error::NoRelease(RELEASES))
}

fn unpack(root: &Path, version: &str, target: &Path) -> Result<(), Error> {
    let write = |source| Error::Write {
        path: target.to_owned(),
        source,
    };
    if target.exists() {
        fs::remove_dir_all(target).map_err(write)?;
    }
    fs::create_dir_all(target).map_err(write)?;
    Step::new(
        "unpack",
        "tar --strip-components 1 --directory target/api-check/released -xzf",
    )
    .arg(format!("{RELEASES}/{version}/module-api.crate"))
    .run(root)?;
    // Without its own workspace Cargo would look for the crate in the one around it.
    let manifest = target.join("Cargo.toml");
    let content = fs::read_to_string(&manifest);
    let content = content.map_err(|source| Error::File {
        path: manifest.clone(),
        source,
    })?;
    fs::write(&manifest, format!("{content}\n[workspace]\n")).map_err(write)
}

/// Describes the public items of a crate as data and returns the path of the file.
fn document(root: &Path, folder: &str, build: &str) -> Result<String, Error> {
    Step::new("rustdoc", "cargo rustdoc --quiet --locked --all-features")
        .arg("--manifest-path")
        .arg(format!("{folder}/Cargo.toml"))
        .arg("--target-dir")
        .arg(build.to_owned())
        .arg("--")
        .arg("-Zunstable-options")
        .arg("--output-format=json")
        .arg("--cap-lints=allow")
        // The format is unstable, but fits the tools because the toolchain is pinned.
        .env("RUSTC_BOOTSTRAP", "1")
        .run(root)?;
    let path = root.join(build).join(DOCUMENTATION);
    Ok(path.to_string_lossy().into_owned())
}

fn load(root: &Path, path: &str) -> Result<Value, Error> {
    let path = root.join(path);
    let text = fs::read_to_string(&path).map_err(|source| Error::File { path, source })?;
    serde_json::from_str(&text).map_err(|source| Error::Json {
        origin: "rustdoc".to_owned(),
        source,
    })
}

/// Released items that do not exist any more with exactly the same signature.
fn changed_items(released: &str, current: &str) -> Result<Vec<String>, Error> {
    let items = |path: &str| -> Result<Vec<String>, Error> {
        let api = public_api::Builder::from_rustdoc_json(path).build()?;
        Ok(api.items().map(ToString::to_string).collect())
    };
    let current: HashSet<String> = items(current)?.into_iter().collect();
    let mut changed = items(released)?;
    changed.retain(|item| !current.contains(item));
    // Methods of traits are listed for every type that has them.
    changed.sort();
    changed.dedup();
    Ok(changed)
}

/// Methods that implementations of a released trait must have now but did not need before.
fn new_duties(released: &Value, current: &Value) -> Vec<String> {
    let known = required_methods(released);
    let traits: HashSet<&str> = traits(released).map(|(name, _)| name).collect();
    let new = required_methods(current)
        .into_iter()
        .filter(|duty| !known.contains(duty));
    let new = new.filter(|(owner, _)| traits.contains(owner));
    new.map(|(owner, method)| format!("{owner}::{method} needs a default body"))
        .collect()
}

fn required_methods(documentation: &Value) -> Vec<(&str, &str)> {
    let method = |id: &Value| {
        let item = documentation.pointer(&format!("/index/{id}"))?;
        let has_body = item.pointer("/inner/function/has_body")?.as_bool()?;
        (!has_body).then(|| item.get("name")?.as_str()).flatten()
    };
    let methods = traits(documentation).flat_map(|(owner, items)| {
        items
            .iter()
            .filter_map(method)
            .map(move |method| (owner, method))
    });
    methods.collect()
}

/// Name and items of all traits. Their names are unique in the interface.
fn traits(documentation: &Value) -> impl Iterator<Item = (&str, &Vec<Value>)> {
    let index = documentation.get("index").and_then(Value::as_object);
    let items = index.into_iter().flatten().map(|(_, item)| item);
    // Traits of the standard library are listed as well, if a type implements them.
    items
        .filter(|item| item.get("crate_id").is_some_and(|id| id == 0))
        .filter_map(|item| {
            let methods = item.pointer("/inner/trait/items")?.as_array()?;
            Some((item.get("name")?.as_str()?, methods))
        })
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};

    use super::*;

    fn documentation(methods: &[(&str, bool)]) -> Value {
        let ids: Vec<usize> = (1..=methods.len()).collect();
        let method = |(id, (name, has_body)): (&usize, &(&str, bool))| {
            let item = json!({ "name": name, "inner": { "function": { "has_body": has_body } } });
            (id.to_string(), item)
        };
        let mut index: Map<String, Value> = ids.iter().zip(methods).map(method).collect();
        let owner =
            json!({ "name": "Tabs", "crate_id": 0, "inner": { "trait": { "items": ids } } });
        index.insert("0".to_owned(), owner);
        json!({ "index": index })
    }

    #[test]
    fn a_new_method_needs_a_default_body() {
        let released = documentation(&[("list", false)]);
        let with_default = documentation(&[("list", false), ("sort", true)]);
        let without = documentation(&[("list", false), ("sort", false)]);

        assert!(new_duties(&released, &with_default).is_empty());
        assert_eq!(
            new_duties(&released, &without),
            ["Tabs::sort needs a default body"]
        );
        assert_eq!(new_duties(&with_default, &without).len(), 1);
    }
}
