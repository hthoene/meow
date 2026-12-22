//! Refuses code that would take too long or too much memory to compile.
//!
//! The effort does not only depend on the size of the code. It grows much faster with the size of a single
//! function, and every call moves values and has to save others, which a few bytes can ask for in masses.

use wasmparser::{BinaryReaderError, BlockType, FunctionBody, Operator, Parser, Payload, TypeRef};

use crate::FileError;

/// For all functions together, in the units of `Module::effort`.
pub const MAX_CODE_BYTES: usize = 4 << 20;
/// For a single function in the same units.
pub const MAX_FUNCTION_BYTES: usize = 384 << 10;

/// Core modules in the component. Tools create up to four.
const MAX_MODULES: usize = 32;
/// Functions that lead into and out of the component.
const MAX_CROSSINGS: usize = 1000;
/// Types of the interface.
const MAX_TYPES: usize = 10_000;
/// For a signature that is not known. More values are not valid anyway.
const MAX_VALUES: usize = 1000;
/// Even an empty function takes this much.
const FUNCTION_BYTES: usize = 128;
/// So many variables make the code of a function twice as expensive.
const LOCALS_PER_SIZE: usize = 256;
/// So many variables cost as much with every call as a byte of code.
const LOCALS_PER_BYTE: usize = 4;

/// What is known about a core module while its code is read.
#[derive(Default)]
struct Module {
    /// How many values each type of a function takes and returns.
    types: Vec<usize>,
    /// The types of the functions, beginning with the imported ones.
    functions: Vec<u32>,
    /// The function whose code comes next.
    next: usize,
}

#[derive(Default)]
struct Total {
    code: usize,
    modules: usize,
    crossings: usize,
    types: usize,
    /// Whether the current section is in a component that is itself a part of one.
    is_in_part: bool,
}

pub(crate) fn check(component: &[u8]) -> Result<(), FileError> {
    let mut total = Total::default();
    let mut module = Module::default();
    for payload in Parser::new(0).parse_all(component) {
        let payload = payload?;
        total.count(&payload)?;
        if matches!(payload, Payload::ModuleSection { .. }) {
            module = Module::default();
        }
        total.code = total.code.saturating_add(module.read(payload)?);
        if total.code > MAX_CODE_BYTES {
            return Err(FileError::CodeTooLarge);
        }
    }
    Ok(())
}

impl Total {
    fn count(&mut self, payload: &Payload<'_>) -> Result<(), FileError> {
        // Tools only put components that describe an interface into another one. Any other could be used many
        // times, with code for each.
        if self.is_in_part && has_code(payload) {
            return Err(FileError::TooManyParts);
        }
        match payload {
            Payload::ModuleSection { .. } => self.modules += 1,
            Payload::ComponentSection { .. } => self.is_in_part = true,
            Payload::End(_) => self.is_in_part = false,
            Payload::ComponentCanonicalSection(functions) => {
                self.crossings += to_size(functions.count());
            }
            Payload::ComponentTypeSection(types) => self.types += to_size(types.count()),
            _ => {}
        }
        let is_too_much =
            self.modules > MAX_MODULES || self.crossings > MAX_CROSSINGS || self.types > MAX_TYPES;
        if is_too_much {
            return Err(FileError::TooManyParts);
        }
        Ok(())
    }
}

const fn has_code(payload: &Payload<'_>) -> bool {
    matches!(
        payload,
        Payload::ModuleSection { .. }
            | Payload::ComponentSection { .. }
            | Payload::ComponentInstanceSection(_)
            | Payload::ComponentCanonicalSection(_)
    )
}

impl Module {
    /// Returns the effort for what was read.
    fn read(&mut self, payload: Payload<'_>) -> Result<usize, FileError> {
        match payload {
            Payload::TypeSection(types) => {
                let known = self.types.len();
                for function in types.into_iter_err_on_gc_types() {
                    let function = function?;
                    let values = function.params().len() + function.results().len();
                    self.types.push(values);
                }
                return Ok(self.types.iter().skip(known).sum());
            }
            Payload::ImportSection(imports) => {
                for import in imports.into_imports() {
                    if let TypeRef::Func(kind) = import?.ty {
                        self.functions.push(kind);
                    }
                }
                self.next = self.functions.len();
            }
            Payload::FunctionSection(functions) => {
                for kind in functions {
                    self.functions.push(kind?);
                }
            }
            Payload::CodeSectionEntry(body) => {
                let effort = self.effort(&body)?;
                self.next += 1;
                if effort > MAX_FUNCTION_BYTES {
                    return Err(FileError::FunctionTooLarge);
                }
                return Ok(effort);
            }
            _ => {}
        }
        Ok(0)
    }

    /// The size of a function in bytes, with more for what costs more than its bytes tell.
    fn effort(&self, body: &FunctionBody<'_>) -> Result<usize, BinaryReaderError> {
        let own = self.values_of(self.next);
        let mut locals = own;
        for group in body.get_locals_reader()? {
            locals = locals.saturating_add(to_size(group?.0));
        }
        let size = body.as_bytes().len();
        let mut effort = (FUNCTION_BYTES + size)
            .saturating_add(locals)
            .saturating_add(size.saturating_mul(locals) / LOCALS_PER_SIZE);
        let saved = locals / LOCALS_PER_BYTE;
        // The most values that a jump can take along.
        let mut carried = own;
        for operator in body.get_operators_reader()? {
            let more = match operator? {
                Operator::Call { function_index } | Operator::ReturnCall { function_index } => {
                    saved + self.values_of(to_size(function_index))
                }
                Operator::CallIndirect { type_index, .. }
                | Operator::ReturnCallIndirect { type_index, .. } => {
                    saved + self.values(type_index)
                }
                Operator::Block { blockty }
                | Operator::Loop { blockty }
                | Operator::If { blockty } => {
                    let values = match blockty {
                        BlockType::Empty => 0,
                        BlockType::Type(_) => 1,
                        BlockType::FuncType(kind) => self.values(kind),
                    };
                    carried = carried.max(values);
                    values
                }
                Operator::Br { .. } | Operator::BrIf { .. } => carried,
                Operator::BrTable { targets } => carried.saturating_mul(to_size(targets.len())),
                // The runtime does these itself, so they are calls as well.
                Operator::MemoryGrow { .. }
                | Operator::MemoryInit { .. }
                | Operator::MemoryCopy { .. }
                | Operator::MemoryFill { .. }
                | Operator::TableInit { .. }
                | Operator::TableCopy { .. }
                | Operator::TableFill { .. }
                | Operator::TableGrow { .. } => saved,
                _ => 0,
            };
            effort = effort.saturating_add(more);
        }
        Ok(effort)
    }

    fn values_of(&self, function: usize) -> usize {
        let kind = self.functions.get(function);
        kind.map_or(MAX_VALUES, |kind| self.values(*kind))
    }

    fn values(&self, kind: u32) -> usize {
        let values = self.types.get(to_size(kind));
        values.copied().unwrap_or(MAX_VALUES)
    }
}

fn to_size(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests;
