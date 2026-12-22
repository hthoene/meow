//! Builds the installer for Windows.
//!
//! The installed folder is laid out as `meow_updater` describes it, so that updates can put further
//! versions next to the first one.

use std::{
    env,
    path::{Path, PathBuf},
};

use meow_updater::{Digest, Installation, InstalledFiles, Version};

use crate::{
    branding::{self, COPYRIGHT},
    bundle::{self, Profile},
    cef::Target,
    error::Error,
    files, runner,
};

const LAUNCHER: &str = "meow-launcher.exe";
/// Where the setup program of Inno Setup puts its compiler.
const COMPILER: &str = r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe";

pub(crate) fn create(root: &Path, target: &Target) -> Result<(), Error> {
    if !target.is_windows() {
        return Err(Error::Target(target.triple.to_owned()));
    }
    let bundle = bundle::create(root, target, Profile::Release)?;
    let launcher = build_launcher(root, target)?;
    branding::apply(root, &launcher, LAUNCHER, "Meow Launcher")?;

    let version = version()?;
    let installed = installed(root, target);
    files::remove_folder(&installed)?;
    let installation = Installation::at(&installed);
    let folder = installation.version_folder(&version);
    files::create_folder(&installed.join("versions"))?;
    files::rename(&bundle, &folder)?;
    files::copy(&launcher, &folder.join(LAUNCHER))?;
    files::copy(&launcher, &installed.join("meow.exe"))?;
    installation.complete(&version, &checksums(&folder)?)?;

    println!("{}", folder.display());
    build_installer(root, target, &installed, &version)
}

/// All parts of Meow share the version of the workspace.
pub(crate) fn version() -> Result<Version, Error> {
    Version::parse(env!("CARGO_PKG_VERSION")).map_err(|_| Error::Version)
}

/// The folder that the installer copies.
pub(crate) fn installed(root: &Path, target: &Target) -> PathBuf {
    root.join("target/package").join(target.triple).join("meow")
}

fn build_launcher(root: &Path, target: &Target) -> Result<PathBuf, Error> {
    let mut args = if cfg!(windows) {
        vec!["build"]
    } else {
        vec!["xwin", "build"]
    };
    args.extend(["--package", "meow-updater", "--bin", "meow-launcher"]);
    args.extend(["--release", "--locked", "--target", target.triple]);
    runner::run(root, "cargo", &args)?;
    let folder = root.join("target").join(target.triple).join("release");
    Ok(folder.join(LAUNCHER))
}

fn build_installer(
    root: &Path,
    target: &Target,
    installed: &Path,
    version: &Version,
) -> Result<(), Error> {
    if !cfg!(windows) {
        println!("Only Windows can build the installer. The folder is ready to use.");
        return Ok(());
    }
    let compiler = env::var("ISCC").unwrap_or_else(|_| COMPILER.to_owned());
    let architecture = if target.triple.starts_with("aarch64") {
        "arm64"
    } else {
        "x64compatible"
    };
    let output = installed.with_file_name("installer");
    let args = [
        "/Qp".to_owned(),
        format!("/DVersion={version}"),
        format!("/DCopyright={COPYRIGHT}"),
        format!("/DArchitecture={architecture}"),
        format!("/DSource={}", installed.display()),
        format!("/O{}", output.display()),
        root.join("packaging/windows/meow.iss")
            .display()
            .to_string(),
    ];
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    runner::run(root, &compiler, &args)?;
    println!("{}", output.display());
    Ok(())
}

/// Lists the files of a version with their checksums.
pub(crate) fn checksums(folder: &Path) -> Result<InstalledFiles, Error> {
    let mut found = InstalledFiles::new();
    let mut open = vec![String::new()];
    while let Some(parent) = open.pop() {
        for name in files::names(&folder.join(&parent))? {
            let path = format!("{parent}{}", name.to_string_lossy());
            let file = folder.join(&path);
            if file.is_dir() {
                open.push(format!("{path}/"));
            } else {
                found.insert(path, Digest::of_file(&file)?);
            }
        }
    }
    Ok(found)
}
