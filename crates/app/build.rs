//! Puts the built interface into the program and lets it find CEF next to itself.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn main() -> io::Result<()> {
    let variable = |name| env::var(name).map_err(io::Error::other);
    let interface = Path::new(&variable("CARGO_MANIFEST_DIR")?).join("../../ui/dist");
    println!("cargo::rerun-if-changed={}", interface.display());

    // Checks run without the interface. A build with `cargo xtask bundle` always has it.
    let mut files = Vec::new();
    if interface.exists() {
        for entry in fs::read_dir(interface.canonicalize()?)? {
            files.push(entry?.path());
        }
        files.sort();
    }
    let output = Path::new(&variable("OUT_DIR")?).join("interface.rs");
    fs::write(output, list(&files))?;

    if variable("CARGO_CFG_TARGET_OS")? == "linux" {
        println!("cargo::rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
    }
    Ok(())
}

fn list(files: &[PathBuf]) -> String {
    let entries: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let name = file.file_name()?.to_str()?;
            Some(format!("({name:?}, include_bytes!({:?}))", file.to_str()?))
        })
        .collect();
    format!("&[{}]", entries.join(", "))
}
