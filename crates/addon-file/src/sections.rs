//! The custom sections of a WebAssembly component.

/// Magic number, version and the mark of a component, which tells it from a core module.
const PREAMBLE: [u8; 8] = [0x00, 0x61, 0x73, 0x6d, 0x0d, 0x00, 0x01, 0x00];
const CUSTOM: u8 = 0;

/// Names and contents of all custom sections of the component itself, not of the modules in it. None if
/// it is not a complete component.
pub(crate) fn custom(bytes: &[u8]) -> Option<Vec<(&str, &[u8])>> {
    let mut rest = bytes.strip_prefix(&PREAMBLE)?;
    let mut found = Vec::new();
    while let Some((kind, after)) = rest.split_first() {
        let (section, after) = take_sized(after)?;
        rest = after;
        if *kind == CUSTOM {
            let (name, content) = take_sized(section)?;
            found.push((str::from_utf8(name).ok()?, content));
        }
    }
    Some(found)
}

pub(crate) fn append(component: &mut Vec<u8>, name: &str, content: &[u8]) {
    let mut section = Vec::new();
    write_size(&mut section, name.len());
    section.extend_from_slice(name.as_bytes());
    section.extend_from_slice(content);
    component.push(CUSTOM);
    write_size(component, section.len());
    component.extend(section);
}

/// Splits after a part that begins with its own size.
fn take_sized(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut size = 0_u64;
    let mut rest = bytes;
    // Sizes have 32 bits, which need five groups of seven.
    for shift in [0, 7, 14, 21, 28] {
        let (byte, after) = rest.split_first()?;
        rest = after;
        size |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return rest.split_at_checked(usize::try_from(size).ok()?);
        }
    }
    None
}

fn write_size(target: &mut Vec<u8>, mut size: usize) {
    loop {
        let group = u8::try_from(size & 0x7f).unwrap_or_default();
        size >>= 7;
        if size == 0 {
            target.push(group);
            return;
        }
        target.push(group | 0x80);
    }
}
