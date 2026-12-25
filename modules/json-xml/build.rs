//! Takes the script and the style for the documents out of the built interface.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn main() -> io::Result<()> {
    let folder = |name| env::var_os(name).map_or_default(PathBuf::from);
    let interface = folder("CARGO_MANIFEST_DIR").join("../../ui/dist");
    println!("cargo::rerun-if-changed={}", interface.display());
    for name in ["json-xml.js", "json-xml.css"] {
        // Checks run without the interface. A build with `cargo xtask bundle` always has it.
        let content = read(&interface.join(name))?;
        fs::write(folder("OUT_DIR").join(name), content)?;
    }
    Ok(())
}

fn read(file: &Path) -> io::Result<Vec<u8>> {
    if file.exists() {
        fs::read(file)
    } else {
        Ok(Vec::new())
    }
}
