//! The functions of the system that CEF calls. `engine-cef/src/redirect.rs` replaces those for files,
//! because the files of protected profiles are encrypted. An update of Chromium could use one that it
//! does not know. So every new name has to be looked at by a person first.

use std::{collections::BTreeSet, fs::File, path::Path};

use object::{
    FileKind, LittleEndian, Object, ObjectSymbol, ReadCache, ReadRef,
    read::{
        elf::ElfFile64,
        pe::{Import, PeFile64},
    },
};

use super::Target;
use crate::{error::Error, files};

/// The targets that Meow is released for.
const TARGETS: [&str; 2] = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"];

/// Those that call the system for Chromium, as they are named in a build of CEF.
const PROGRAMS: [&str; 4] = ["bootstrap.exe", "chrome_elf.dll", "libcef.dll", "libcef.so"];

/// Writes down all functions as known. The changes belong into the review of an update.
pub(crate) fn record(root: &Path) -> Result<(), Error> {
    for triple in TARGETS {
        let folder = super::load(root, Target::find(triple)?)?;
        let names: Vec<_> = find(&folder)?.into_iter().collect();
        files::write(&list(root, triple), names.join("\n") + "\n")?;
    }
    Ok(())
}

/// Fails if CEF calls something that nobody has looked at.
pub(crate) fn check(root: &Path, target: &Target) -> Result<(), Error> {
    if !TARGETS.contains(&target.triple) {
        return Ok(());
    }
    let known = files::read(&list(root, target.triple))?;
    let known: BTreeSet<_> = known.lines().collect();
    let used = find(&super::load(root, target)?)?;
    let new: Vec<_> = used
        .into_iter()
        .filter(|name| !known.contains(name.as_str()))
        .collect();
    if new.is_empty() {
        Ok(())
    } else {
        Err(Error::UnknownImports(new))
    }
}

fn list(root: &Path, triple: &str) -> std::path::PathBuf {
    root.join("xtask/fixtures/cef-imports")
        .join(format!("{triple}.txt"))
}

/// The names of all functions, with the library if the program names one.
fn find(folder: &Path) -> Result<BTreeSet<String>, Error> {
    let mut found = BTreeSet::new();
    for name in PROGRAMS {
        let path = folder.join(name);
        if !path.exists() {
            continue;
        }
        let file = File::open(&path).map_err(Error::file(&path))?;
        // They are several hundred megabytes large, and only little of that matters.
        let content = ReadCache::new(file);
        let names = read(&content).map_err(|source| Error::Program { path, source })?;
        found.extend(names);
    }
    Ok(found)
}

fn read<'data, R: ReadRef<'data>>(content: R) -> object::Result<Vec<String>> {
    match FileKind::parse(content)? {
        FileKind::Pe64 => read_windows(&PeFile64::parse(content)?),
        _ => read_linux(&ElfFile64::parse(content)?),
    }
}

fn read_linux<'data, R: ReadRef<'data>>(
    program: &ElfFile64<'data, LittleEndian, R>,
) -> object::Result<Vec<String>> {
    let symbols = program.dynamic_symbols();
    let imported = symbols.filter(ObjectSymbol::is_undefined);
    let names = imported.map(|symbol| symbol.name().map(str::to_owned));
    names.filter(|name| name != &Ok(String::new())).collect()
}

fn read_windows<'data, R: ReadRef<'data>>(
    program: &PeFile64<'data, R>,
) -> object::Result<Vec<String>> {
    let mut names = Vec::new();
    if let Some(table) = program.import_table()? {
        let mut libraries = table.descriptors()?;
        while let Some(library) = libraries.next()? {
            let name = table.name(library.name.get(LittleEndian))?;
            let mut functions = table.thunks(library.original_first_thunk.get(LittleEndian))?;
            while let Some(function) = functions.next::<object::pe::ImageNtHeaders64>()? {
                names.push(describe(
                    name,
                    &table.import::<object::pe::ImageNtHeaders64>(function)?,
                ));
            }
        }
    }
    if let Some(table) = program.delay_load_import_table()? {
        let mut libraries = table.descriptors()?;
        while let Some(library) = libraries.next()? {
            let name = table.name(library.dll_name_rva.get(LittleEndian))?;
            let mut functions = table.thunks(library.import_name_table_rva.get(LittleEndian))?;
            while let Some(function) = functions.next::<object::pe::ImageNtHeaders64>()? {
                names.push(describe(
                    name,
                    &table.import::<object::pe::ImageNtHeaders64>(function)?,
                ));
            }
        }
    }
    Ok(names)
}

fn describe(library: &[u8], import: &Import<'_>) -> String {
    let library = String::from_utf8_lossy(library).to_lowercase();
    match import {
        Import::Ordinal(number) => format!("{library} {number}"),
        Import::Name(_, name) => format!("{library} {}", String::from_utf8_lossy(name)),
    }
}
