//! The file in which an add-on is passed on, `<name>.meow`.
//!
//! It is the WebAssembly component of the add-on itself. The manifest and the files of its pages are in
//! custom sections, which WebAssembly provides for such additions:
//!
//! | Name of the section | Content                                              |
//! | ------------------- | ---------------------------------------------------- |
//! | `meow-module.json`  | The manifest, exactly once                           |
//! | `meow-file:<path>`  | A file for pages, panels and icons, once per path    |
//!
//! Nothing is compressed and nothing has to be unpacked. A path is only ever compared with the one that a
//! page asks for and never leads to a file on the disk.
//!
//! Files come from strangers. Everything is checked before anything of it is shown or stored.

mod check;
mod code;
mod sections;

use std::collections::BTreeMap;

use meow_module_api::{ApiVersion, Incompatible, Manifest, pages::Resource};

pub use crate::code::{MAX_CODE_BYTES, MAX_FUNCTION_BYTES};

/// The extension of the file.
pub const EXTENSION: &str = "meow";
/// The largest file that is accepted.
pub const MAX_SIZE_BYTES: usize = 32 << 20;

const MANIFEST: &str = "meow-module.json";
const FILE_PREFIX: &str = "meow-file:";
const MAX_MANIFEST_BYTES: usize = 256 << 10;

/// Why something is no add-on that this Meow can use.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FileError {
    #[error("the file is larger than {} MB", MAX_SIZE_BYTES >> 20)]
    TooLarge,
    /// Something else, or cut off.
    #[error("the file is no complete WebAssembly component")]
    NoComponent,
    #[error("the component has no section `{MANIFEST}`")]
    NoManifest,
    #[error("the section `{0}` exists twice")]
    Repeated(String),
    #[error("`{0}` is not a valid path for a file")]
    Path(String),
    #[error("the code is larger than {} MB", MAX_CODE_BYTES >> 20)]
    CodeTooLarge,
    #[error("a function is larger than {} KB", MAX_FUNCTION_BYTES >> 10)]
    FunctionTooLarge,
    #[error("the component consists of too many parts")]
    TooManyParts,
    /// The manifest is wrong, or the add-on was built for a newer Meow.
    #[error(transparent)]
    Manifest(#[from] Incompatible),
}

impl From<wasmparser::BinaryReaderError> for FileError {
    fn from(_: wasmparser::BinaryReaderError) -> Self {
        Self::NoComponent
    }
}

/// An add-on that passed all checks except for those of its code.
#[expect(missing_debug_implementations, reason = "the content is long")]
pub struct AddOnFile {
    bytes: Vec<u8>,
    manifest: Manifest,
}

impl AddOnFile {
    /// Checks the content of a file. `offered` is the module interface of this Meow.
    pub fn parse(bytes: Vec<u8>, offered: ApiVersion) -> Result<Self, FileError> {
        if bytes.len() > MAX_SIZE_BYTES {
            return Err(FileError::TooLarge);
        }
        let contents = Contents::find(&bytes)?;
        if contents.manifest.len() > MAX_MANIFEST_BYTES {
            return Err(check::invalid("the manifest is too long"));
        }
        let text = str::from_utf8(contents.manifest);
        let text = text.map_err(|_| check::invalid("the manifest is no text"))?;
        let manifest = Manifest::from_json(text, offered)?;
        check::check(&manifest, |path| contents.files.contains_key(path))?;
        Ok(Self { bytes, manifest })
    }

    /// Creates a file from a component, its manifest and the files of its pages by their paths.
    pub fn pack(
        mut component: Vec<u8>,
        manifest: &str,
        files: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, FileError> {
        sections::append(&mut component, MANIFEST, manifest.as_bytes());
        for (path, content) in files {
            sections::append(&mut component, &format!("{FILE_PREFIX}{path}"), content);
        }
        let file = Self::parse(component, ApiVersion::CURRENT)?;
        file.check_code()?;
        Ok(file)
    }

    /// Whether Meow accepts the code. Has to come before it is compiled for the first time.
    pub fn check_code(&self) -> Result<(), FileError> {
        code::check(&self.bytes)
    }

    pub const fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The whole file, which is also the component.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// The file with this path for a page.
    pub fn file(&self, path: &str) -> Option<Resource> {
        let content = *Contents::find(&self.bytes).ok()?.files.get(path)?;
        Some(Resource::new(mime_type(path), content.to_vec()))
    }
}

/// What the custom sections contain.
struct Contents<'a> {
    manifest: &'a [u8],
    files: BTreeMap<&'a str, &'a [u8]>,
}

impl<'a> Contents<'a> {
    fn find(bytes: &'a [u8]) -> Result<Self, FileError> {
        let mut manifest = None;
        let mut files = BTreeMap::new();
        for (name, content) in sections::custom(bytes).ok_or(FileError::NoComponent)? {
            let known = if name == MANIFEST {
                manifest.replace(content)
            } else if let Some(path) = name.strip_prefix(FILE_PREFIX) {
                if !check::is_path(path) {
                    return Err(FileError::Path(path.to_owned()));
                }
                files.insert(path, content)
            } else {
                None
            };
            if known.is_some() {
                return Err(FileError::Repeated(name.to_owned()));
            }
        }
        let manifest = manifest.ok_or(FileError::NoManifest)?;
        Ok(Self { manifest, files })
    }
}

fn mime_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "txt" => "text/plain",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests;
