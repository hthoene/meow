use super::*;

const CALL: [u8; 2] = [0x10, 0];
const END: u8 = 0x0b;
const NOP: u8 = 0x01;

fn number(number: usize) -> Vec<u8> {
    let mut rest = number;
    let mut bytes = Vec::new();
    while rest > 0x7f {
        bytes.push(u8::try_from(rest & 0x7f).unwrap() | 0x80);
        rest >>= 7;
    }
    bytes.push(u8::try_from(rest).unwrap());
    bytes
}

fn section(id: u8, content: &[u8]) -> Vec<u8> {
    [&[id], &*number(content.len()), content].concat()
}

/// A component with a core module of `count` equal functions, which take `values` numbers.
fn component(count: usize, values: usize, locals: usize, code: &[u8]) -> Vec<u8> {
    let kind = [&[1, 0x60], &*number(values), &vec![0x7f; values], &[0]].concat();
    let functions = [number(count), vec![0; count]].concat();
    let body = [&[1], &*number(locals), &[0x7f], code, &[END]].concat();
    let bodies = [number(body.len()), body].concat().repeat(count);
    let module = [
        b"\0asm\x01\0\0\0".to_vec(),
        section(1, &kind),
        section(3, &functions),
        section(10, &[number(count), bodies].concat()),
    ];
    [b"\0asm\x0d\0\x01\0".to_vec(), section(1, &module.concat())].concat()
}

fn problem(count: usize, values: usize, locals: usize, code: &[u8]) -> Option<FileError> {
    check(&component(count, values, locals, code)).err()
}

#[test]
fn large_code_is_refused() {
    let large = vec![NOP; MAX_FUNCTION_BYTES / 2];
    let count = MAX_CODE_BYTES / large.len();
    assert_eq!(problem(count, 0, 1, &large), None);
    let too_many = problem(count + 1, 0, 1, &large);
    assert_eq!(too_many, Some(FileError::CodeTooLarge));
    let larger = vec![NOP; MAX_FUNCTION_BYTES];
    assert_eq!(problem(1, 0, 1, &larger), Some(FileError::FunctionTooLarge));
}

#[test]
fn small_code_that_takes_long_is_refused() {
    let too_large = Some(FileError::FunctionTooLarge);
    assert_eq!(problem(1, 1, 1, &CALL.repeat(1000)), None);
    // Every call moves many values, or has to save many variables.
    assert_eq!(problem(1, 500, 1, &CALL.repeat(1000)), too_large);
    assert_eq!(problem(1, 1, 2000, &CALL.repeat(1000)), too_large);
    assert_eq!(problem(1, 0, 2000, &vec![NOP; 50_000]), too_large);
    // Many tiny functions cost more than their few bytes.
    let many = MAX_CODE_BYTES / FUNCTION_BYTES;
    assert_eq!(problem(many, 0, 1, &[]), Some(FileError::CodeTooLarge));
}

#[test]
fn a_component_consists_of_few_parts() {
    let module = section(1, b"\0asm\x01\0\0\0");
    let start = b"\0asm\x0d\0\x01\0".to_vec();
    let with = |parts: &[u8]| check(&[&start, parts].concat()).err();
    assert_eq!(with(&module.repeat(MAX_MODULES)), None);
    let too_many = Some(FileError::TooManyParts);
    assert_eq!(with(&module.repeat(MAX_MODULES + 1)), too_many);

    // Another component may only describe an interface.
    assert_eq!(with(&section(4, &start)), None);
    let inner = section(4, &[start.clone(), module].concat());
    assert_eq!(with(&inner), too_many);
}
