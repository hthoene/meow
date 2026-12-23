//! Checks an add-on without compiling its code.

use std::ops::Range;

use wasmparser::{Parser, Payload};
use wasmtime::{Engine, Module};

/// The numbers of sections: one with functions, and one of a component with a core module.
const CODE: u8 = 10;
const CORE_MODULE: u8 = 1;
const COMPONENT: u8 = 4;
/// The length, no variables, `unreachable` and `end`. This fits every signature.
const EMPTY_FUNCTION: [u8; 4] = [3, 0, 0x00, 0x0b];
const HEADER_BYTES: usize = 8;

/// Checks the code and returns the component with empty functions instead. Compiling that takes little time,
/// and shows whether everything else is right.
pub(crate) fn outline(engine: &Engine, component: &[u8]) -> wasmtime::Result<Vec<u8>> {
    let mut outline = header(component).to_vec();
    // The core module or the component inside the component that is being read, and its new content.
    let mut module: Option<Vec<u8>> = None;
    let mut is_in_component = false;
    for payload in Parser::new(0).parse_all(component) {
        let payload = payload?;
        match &payload {
            Payload::ModuleSection {
                unchecked_range, ..
            } if !is_in_component => {
                let content = part(component, unchecked_range)?;
                Module::validate(engine, content)?;
                module = Some(header(content).to_vec());
            }
            Payload::ComponentSection {
                unchecked_range, ..
            } if !is_in_component => {
                is_in_component = true;
                append_section(&mut outline, COMPONENT, part(component, unchecked_range)?);
            }
            Payload::End(_) => {
                is_in_component = false;
                if let Some(module) = module.take() {
                    append_section(&mut outline, CORE_MODULE, &module);
                }
            }
            Payload::CodeSectionStart { count, .. } => {
                if let Some(module) = &mut module {
                    append_section(module, CODE, &empty_functions(*count));
                }
            }
            Payload::CustomSection(_) | Payload::CodeSectionEntry(_) => {}
            _ if is_in_component => {}
            _ => {
                if let Some((id, range)) = payload.as_section() {
                    let into = module.as_mut().unwrap_or(&mut outline);
                    append_section(into, id, part(component, &range)?);
                }
            }
        }
    }
    Ok(outline)
}

fn empty_functions(count: u32) -> Vec<u8> {
    let mut content = Vec::new();
    append_number(&mut content, count);
    for _ in 0..count {
        content.extend(EMPTY_FUNCTION);
    }
    content
}

/// The version, with which every module and component begins.
fn header(bytes: &[u8]) -> &[u8] {
    bytes.get(..HEADER_BYTES).unwrap_or(bytes)
}

fn part<'a>(component: &'a [u8], range: &Range<u64>) -> wasmtime::Result<&'a [u8]> {
    let range = usize::try_from(range.start)?..usize::try_from(range.end)?;
    let part = component.get(range);
    part.ok_or_else(|| wasmtime::format_err!("a section is longer than the file"))
}

fn append_section(into: &mut Vec<u8>, id: u8, content: &[u8]) {
    into.push(id);
    // A file is far smaller than 4 GB. With any other length the result would not be valid.
    append_number(into, u32::try_from(content.len()).unwrap_or(u32::MAX));
    into.extend(content);
}

/// In the format of WebAssembly, seven bits per byte beginning with the lowest.
fn append_number(into: &mut Vec<u8>, mut number: u32) {
    loop {
        let [low, ..] = number.to_le_bytes();
        number >>= 7;
        if number == 0 {
            into.push(low);
            return;
        }
        into.push(low | 0x80);
    }
}

#[cfg(test)]
mod tests {
    use crate::{LoadError, Runtime};

    const RELEASE: &[u8] = include_bytes!("../../module-api/compat/1.0/add-on.wasm");

    #[test]
    fn an_add_on_is_checked_without_its_code() {
        assert_eq!(Runtime::check(RELEASE), Ok(()));

        let damage = |found: &[u8], new: &[u8]| {
            let at = RELEASE.windows(found.len()).position(|part| part == found);
            let mut damaged = RELEASE.to_vec();
            damaged[at.unwrap()..][..new.len()].copy_from_slice(new);
            Runtime::check(&damaged)
        };
        // The code of the function that crashes on purpose, and the name of an interface of Meow.
        let crash = damage(&[0x00, 0x00, 0x0b], &[0x00, 0x1a, 0x0b]);
        assert!(matches!(crash, Err(LoadError::Invalid(_))), "{crash:?}");
        let missing = damage(b"meow:module/storage", b"meow:module/starage");
        assert!(
            matches!(missing, Err(LoadError::Incompatible(_))),
            "{missing:?}"
        );
    }
}
