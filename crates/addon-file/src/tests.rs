use std::fs;

use super::*;

const RELEASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../module-api/compat/1.0");

fn component() -> Vec<u8> {
    fs::read(format!("{RELEASE}/add-on.wasm")).unwrap()
}

fn pages() -> BTreeMap<String, Vec<u8>> {
    let pages = [("index.html", "<p>Page"), ("panel.html", "<p>Panel")];
    pages
        .map(|(path, content)| (path.to_owned(), content.into()))
        .into()
}

fn pack(manifest: &str) -> Result<AddOnFile, FileError> {
    AddOnFile::pack(component(), manifest, &BTreeMap::new())
}

fn manifest(changes: &str) -> String {
    format!(r#"{{"id": "notes", "name": "Notes", "version": "1", "api": "1.0", {changes}}}"#)
}

fn problem(manifest: &str) -> String {
    match pack(manifest) {
        Err(FileError::Manifest(Incompatible::Invalid(problem))) => problem,
        other => panic!("{manifest}: {:?}", other.err()),
    }
}

#[test]
fn a_packed_add_on_is_read_again() {
    let text = fs::read_to_string(format!("{RELEASE}/meow-module.json")).unwrap();
    let packed = AddOnFile::pack(component(), &text, &pages()).unwrap();
    let read = AddOnFile::parse(packed.into_bytes(), ApiVersion::CURRENT).unwrap();

    assert_eq!(read.manifest().id, "compat.add-on");
    let page = read.file("panel.html").unwrap();
    assert_eq!((&*page.mime, &*page.body), ("text/html", &b"<p>Panel"[..]));
    assert!(read.file("meow-module.json").is_none());
}

#[test]
fn foreign_and_damaged_files_are_refused() {
    let parse = |bytes: &[u8]| AddOnFile::parse(bytes.to_vec(), ApiVersion::CURRENT).err();
    assert_eq!(parse(b""), Some(FileError::NoComponent));
    assert_eq!(
        parse(b"PK\x03\x04 an archive"),
        Some(FileError::NoComponent)
    );
    assert_eq!(parse(b"\0asm\x01\0\0\0"), Some(FileError::NoComponent));
    assert_eq!(parse(&component()), Some(FileError::NoManifest));
    let whole = pack(&manifest(r#""author": "Me""#)).unwrap().into_bytes();
    for end in [whole.len() - 1, whole.len() / 2, 9] {
        assert_eq!(parse(&whole[..end]), Some(FileError::NoComponent), "{end}");
    }
    assert_eq!(
        parse(&vec![0; MAX_SIZE_BYTES + 1]),
        Some(FileError::TooLarge)
    );
}

#[test]
fn a_file_cannot_contradict_itself() {
    let text = manifest(r#""author": "Me""#);
    let twice = pack(&text).unwrap().into_bytes();
    let twice = AddOnFile::pack(twice, &text, &BTreeMap::new()).err();
    assert_eq!(twice, Some(FileError::Repeated(MANIFEST.to_owned())));

    for path in ["../a.html", "/a.html", "a//b", "a\\b", "C:/a", "a/./b", ""] {
        let files = [(path.to_owned(), Vec::new())].into();
        let refused = AddOnFile::pack(component(), &text, &files).err();
        assert_eq!(refused, Some(FileError::Path(path.to_owned())), "{path}");
    }
}

#[test]
fn a_newer_interface_is_told_from_a_wrong_manifest() {
    let newer = r#"{"id": "x", "name": "X", "version": "1", "api": "1.999", "events": ["new"]}"#;
    let refused = pack(newer).err();
    assert!(matches!(
        refused,
        Some(FileError::Manifest(Incompatible::NeedsApi { .. }))
    ));
}

#[test]
fn ids_have_to_work_as_folder_and_as_address() {
    for id in ["nul", "com1.x", "a.", "a..b", "1", "a.7", "a.0x1"] {
        let text = format!(r#"{{"id": "{id}", "name": "X", "version": "1", "api": "1.0"}}"#);
        assert!(problem(&text).contains("cannot be used"), "{id}");
    }
    for id in ["notes", "7.example.notes-2", "console", "com.example"] {
        let text = format!(r#"{{"id": "{id}", "name": "X", "version": "1", "api": "1.0"}}"#);
        assert!(pack(&text).is_ok(), "{id}");
    }
}

#[test]
fn texts_cannot_deceive_the_user() {
    let long = "x".repeat(301);
    assert!(problem(&manifest(&format!(r#""description": "{long}""#))).contains("longer"));
    let reversed = manifest(r#""author": "\u202egnihton""#);
    assert!(problem(&reversed).contains("invisible"));
    for blank in ["\u{3164}", "\u{e0041}", "a\u{ad}b"] {
        let text = manifest(&format!(r#""author": "{blank}""#));
        assert!(problem(&text).contains("invisible"), "{blank:?}");
    }
    let hidden = r#""translations": [{"language": "de", "texts": {"Notes": "a\u0000"}}]"#;
    assert!(problem(&manifest(hidden)).contains("invisible"));
}

#[test]
fn the_files_of_pages_have_to_be_there() {
    let page = r#""contributes": {"pages": [{"path": "a", "title": "A", "file": "a.html"}]}"#;
    assert!(problem(&manifest(page)).contains("`a.html` is missing"));
}

#[test]
fn websites_are_real_names_and_nothing_that_misleads() {
    let sites = |site: &str| manifest(&format!(r#""sites": ["{site}"]"#));
    for site in [
        "https://*.\u{202e}gro.elpmaxe/*",
        "https://example.org, only for help/*",
        "https://m\u{fc}ller.example/*",
        "https://a..example/*",
        "https://[::1/*",
    ] {
        assert!(problem(&sites(site)).contains("is no website"), "{site}");
    }
    for site in [
        "<all_urls>",
        "*://*/*",
        "file:///*",
        "https://*.Example.org/a b/*",
        "http://[::1]/*",
        "http://127.0.0.1/*",
        "https://xn--mller-kva.example/*",
    ] {
        assert!(pack(&sites(site)).is_ok(), "{site}");
    }
}
