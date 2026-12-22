//! Puts Meow and the files it needs at runtime into one folder that can be started from anywhere.

use std::path::{Path, PathBuf};

use crate::{branding, cef, cef::Target, error::Error, files, runner, update_keys};

/// Files of CEF that only matter for building.
const BUILD_FILES: [&str; 10] = [
    "CMakeLists.txt",
    "archive.json",
    "bootstrap.exe",
    "bootstrapc.exe",
    "cmake",
    "include",
    "libcef.lib",
    "libcef_dll",
    "locales",
    "meow-cef-version",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Profile {
    Debug,
    Release,
}

/// Builds Meow and returns the folder.
pub(crate) fn create(root: &Path, target: &Target, profile: Profile) -> Result<PathBuf, Error> {
    if target.triple.contains("apple") {
        return Err(Error::Target(target.triple.to_owned()));
    }
    let cef = cef::load(root, target)?;
    if !root.join("ui/node_modules").exists() {
        runner::run(root, "npm", &["--prefix", "ui", "ci"])?;
    }
    runner::run(root, "npm", &["--prefix", "ui", "run", "--silent", "build"])?;
    let built = build(root, target, profile)?;

    let name = match profile {
        Profile::Debug => "debug",
        Profile::Release => "release",
    };
    let folder = root.join("target/bundle").join(target.triple).join(name);
    files::remove_folder(&folder)?;
    files::create_folder(&folder.join("locales"))?;
    copy_folder(&cef, &folder)?;
    copy_folder(&cef.join("locales"), &folder.join("locales"))?;
    if target.is_windows() {
        // CEF's executable sets up the sandbox and then loads the library with its own name.
        files::copy(&cef.join("bootstrap.exe"), &folder.join("meow.exe"))?;
        files::copy(&built.join("meow_app.dll"), &folder.join("meow.dll"))?;
        for name in ["meow.exe", "meow.dll"] {
            branding::apply(root, &folder.join(name), name, "Meow")?;
        }
    } else {
        files::copy(&built.join("meow"), &folder.join("meow"))?;
        if profile == Profile::Release {
            let library = folder.join("libcef.so");
            runner::run(root, "strip", &[&library.to_string_lossy()])?;
        }
    }
    Ok(folder)
}

/// Returns the folder with the results.
fn build(root: &Path, target: &Target, profile: Profile) -> Result<PathBuf, Error> {
    let crosses = target.is_windows() && !cfg!(windows);
    let mut args = if crosses {
        vec!["xwin", "build"]
    } else {
        vec!["build"]
    };
    args.extend(["--package", "meow", "--locked"]);
    // Naming the own system as target would put everything into another folder and build it again.
    let is_host = Target::host().is_ok_and(|host| host.triple == target.triple);
    if !is_host {
        args.extend(["--target", target.triple]);
    }
    args.push(if target.is_windows() {
        "--lib"
    } else {
        "--bins"
    });
    let name = match profile {
        Profile::Debug => "debug",
        Profile::Release => {
            args.push("--release");
            "release"
        }
    };
    let keys = update_keys::load(root)?;
    let env = keys.as_deref().map(|keys| ("MEOW_UPDATE_KEYS", keys));
    runner::run_with(root, "cargo", &args, env)?;
    let mut folder = root.join("target");
    if !is_host {
        folder.push(target.triple);
    }
    Ok(folder.join(name))
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), Error> {
    for name in files::names(from)? {
        if !BUILD_FILES.iter().any(|build_file| *build_file == name) {
            files::copy(&from.join(&name), &to.join(&name))?;
        }
    }
    Ok(())
}
