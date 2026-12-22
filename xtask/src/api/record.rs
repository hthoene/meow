//! Stores the current module interface as a released version.

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{CRATE, RELEASES};
use crate::{error::Error, runner::Step};

const ADD_ON: &str = "crates/module-api/compat/add-on";
const ADD_ON_BUILD: &str = "target/api-record";

pub(crate) fn record(root: &Path) -> Result<(), Error> {
    let version = version(root)?;
    let (release, _) = version.rsplit_once('.').unwrap_or((&version, ""));
    let folder = format!("{RELEASES}/{release}");
    let target = root.join(&folder);
    if target.exists() {
        fs::remove_dir_all(&target).map_err(|source| Error::Write {
            path: target.clone(),
            source,
        })?;
    }

    Step::new(
        "package",
        "cargo package --package meow-module-api --no-verify --allow-dirty",
    )
    .run(root)?;
    let package = format!("target/package/meow-module-api-{version}.crate");
    copy(&root.join(package), &target.join("module-api.crate"))?;
    copy_folder(&root.join(CRATE).join("wit"), &target.join("wit"))?;
    copy(
        &root.join(ADD_ON).join("meow-module.json"),
        &target.join("meow-module.json"),
    )?;
    build_add_on(root, &folder)?;
    // The tests write what they would otherwise compare.
    Step::new(
        "behaviour",
        "cargo test --package meow-addon-runtime --test compatibility",
    )
    .env("MEOW_RECORD_RELEASE", release.to_owned())
    .run(root)?;
    println!("recorded {folder}");
    Ok(())
}

/// Version of the interface, from Cargo.
fn version(root: &Path) -> Result<String, Error> {
    let id = Step::new("version", "cargo pkgid --package meow-module-api").run(root)?;
    let version = id.trim().rsplit(['#', '@']).next().unwrap_or_default();
    Ok(version.to_owned())
}

fn build_add_on(root: &Path, folder: &str) -> Result<(), Error> {
    let home = std::env::home_dir().unwrap_or_default();
    let cargo = std::env::var_os("CARGO_HOME").map_or(home.join(".cargo"), PathBuf::from);
    Step::new("add-on", "cargo build --release --locked --target wasm32-unknown-unknown")
        .arg("--manifest-path")
        .arg(format!("{ADD_ON}/Cargo.toml"))
        .arg("--target-dir")
        .arg(ADD_ON_BUILD)
        // Panic messages would contain the folders of whoever records.
        .env("RUSTFLAGS", format!("--remap-path-prefix={}=cargo", cargo.display()))
        .run(root)?;
    Step::new("component", "wasm-tools component new")
        .arg(format!(
            "{ADD_ON_BUILD}/wasm32-unknown-unknown/release/compat_add_on.wasm"
        ))
        .arg("--output")
        .arg(format!("{folder}/add-on.wasm"))
        .run(root)
        .map(drop)
}

fn copy(from: &Path, to: &Path) -> Result<(), Error> {
    let write = |source| Error::Write {
        path: to.to_owned(),
        source,
    };
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(write)?;
    }
    fs::copy(from, to).map(drop).map_err(write)
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), Error> {
    let read = |source| Error::File {
        path: from.to_owned(),
        source,
    };
    for entry in fs::read_dir(from).map_err(read)? {
        let entry = entry.map_err(read)?;
        copy(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}
