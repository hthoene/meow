//! How a row is stored.

use super::Value;

/// The part of a row that lies in its cell.
pub(super) struct Payload<'a> {
    pub(super) local: &'a [u8],
    /// The page where the rest begins.
    pub(super) next: Option<u64>,
}

impl<'a> Payload<'a> {
    /// `size` is the one of the whole row, and `usable` is what a page has room for.
    pub(super) fn new(cell: &'a [u8], size: usize, usable: usize, is_table: bool) -> Option<Self> {
        let share = |of_255: usize| Some(usable.checked_sub(12)? * of_255 / 255);
        let largest = if is_table {
            usable.checked_sub(35)?
        } else {
            share(64)?.checked_sub(23)?
        };
        if size <= largest {
            let local = cell.get(..size)?;
            return Some(Self { local, next: None });
        }
        let smallest = share(32)?.checked_sub(23)?;
        let fitting = smallest + (size - smallest) % (usable - 4);
        let length = if fitting <= largest {
            fitting
        } else {
            smallest
        };
        Some(Self {
            local: cell.get(..length)?,
            next: Some(unsigned(cell, length, 4)?),
        })
    }
}

/// Reads the types of all columns and then their values.
pub(super) fn values(record: &[u8]) -> Option<Vec<Value>> {
    let (header_bytes, types) = variable(record)?;
    let header_bytes = usize::try_from(header_bytes).ok()?;
    let mut types = types.get(..header_bytes.checked_sub(record.len() - types.len())?)?;
    let mut start = header_bytes;
    let mut values = Vec::new();
    while !types.is_empty() {
        let (kind, rest) = variable(types)?;
        types = rest;
        let length = match kind {
            0 | 8 | 9 => 0,
            1..=4 => kind,
            5 => 6,
            6 | 7 => 8,
            12.. => (kind - 12) / 2,
            _ => return None,
        };
        let end = start.checked_add(usize::try_from(length).ok()?)?;
        let bytes = record.get(start..end)?;
        values.push(match kind {
            0 => Value::Null,
            1..=6 => Value::Number(signed(bytes)),
            7 => Value::Real(f64::from_be_bytes(bytes.try_into().ok()?)),
            8 | 9 => Value::Number(kind - 8),
            _ if kind % 2 == 0 => Value::Blob(bytes.to_vec()),
            _ => Value::Text(String::from_utf8_lossy(bytes).into_owned()),
        });
        start = end;
    }
    Some(values)
}

/// A number of up to 9 bytes. All but the last one have their highest bit set.
pub(super) fn variable(bytes: &[u8]) -> Option<(i64, &[u8])> {
    let mut number = 0;
    for (index, byte) in bytes.iter().enumerate().take(8) {
        number = number << 7 | i64::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some((number, bytes.get(index + 1..)?));
        }
    }
    Some((number << 8 | i64::from(*bytes.get(8)?), bytes.get(9..)?))
}

pub(super) fn unsigned(bytes: &[u8], start: usize, length: usize) -> Option<u64> {
    let bytes = bytes.get(start..start.checked_add(length)?)?;
    let add = |number, byte: &u8| number << 8 | u64::from(*byte);
    Some(bytes.iter().fold(0, add))
}

fn signed(bytes: &[u8]) -> i64 {
    let is_negative = bytes.first().is_some_and(|first| first & 0x80 != 0);
    let add = |number, byte: &u8| number << 8 | i64::from(*byte);
    bytes.iter().fold(if is_negative { -1 } else { 0 }, add)
}
