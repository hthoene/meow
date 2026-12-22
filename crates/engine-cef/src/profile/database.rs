//! Reads which version a database of Chromium has.
//!
//! Chromium stores it in the table `meta` of a SQLite file. The format of these files never changes
//! (<https://sqlite.org/fileformat2.html>), so the few parts needed here do not justify a whole SQLite.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const MAGIC: &[u8; 16] = b"SQLite format 3\0";
/// The first page starts with a header for the whole file.
const FILE_HEADER_BYTES: usize = 100;
const TABLE_LEAF: u8 = 0x0d;
const TABLE_INTERIOR: u8 = 0x05;
/// Protects against damaged files whose pages point to each other. The lists are much shorter.
const MAX_PAGES: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Schema {
    pub(super) version: i64,
    /// The oldest version of the schema whose Chromium still understands this one.
    pub(super) readable_from: i64,
}

pub(super) fn is_database(path: &Path) -> bool {
    let mut start = [0; MAGIC.len()];
    File::open(path).is_ok_and(|mut file| file.read_exact(&mut start).is_ok() && start == *MAGIC)
}

impl Schema {
    /// Returns nothing if the file is damaged or has no version.
    pub(super) fn read(path: &Path) -> Option<Self> {
        let mut pages = Pages::open(path)?;
        let tables = pages.rows(1)?;
        let meta = tables.iter().find(|row| {
            let is = |column, text: &str| row.get(column) == Some(&Value::Text(text.to_owned()));
            is(0, "table") && is(1, "meta")
        })?;
        let rows = pages.rows(meta.get(3)?.number()?)?;
        let number = |name: &str| {
            let row = rows
                .iter()
                .find(|row| row.first() == Some(&Value::Text(name.to_owned())))?;
            row.get(1)?.number()
        };
        Some(Self {
            version: number("version")?,
            readable_from: number("last_compatible_version")?,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Value {
    Text(String),
    Number(i64),
    /// Not needed here, or continued on another page.
    Other,
}

impl Value {
    fn number(&self) -> Option<i64> {
        match self {
            Self::Text(text) => text.parse().ok(),
            Self::Number(number) => Some(*number),
            Self::Other => None,
        }
    }
}

struct Pages {
    file: File,
    size_bytes: usize,
}

impl Pages {
    fn open(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let mut header = [0; FILE_HEADER_BYTES];
        file.read_exact(&mut header).ok()?;
        let size_bytes = match unsigned(&header, 16, 2)? {
            1 => 65536,
            size => usize::try_from(size).ok()?,
        };
        (header.starts_with(MAGIC) && size_bytes >= 512).then_some(Self { file, size_bytes })
    }

    /// All rows of the table that starts at the page `root`.
    fn rows(&mut self, root: i64) -> Option<Vec<Vec<Value>>> {
        let mut rows = Vec::new();
        let mut open = vec![root];
        let mut read = 0;
        while let Some(number) = open.pop() {
            read += 1;
            if read > MAX_PAGES {
                return None;
            }
            let page = self.page(number)?;
            let header = if number == 1 { FILE_HEADER_BYTES } else { 0 };
            let kind = *page.get(header)?;
            let cells = usize::try_from(unsigned(&page, header + 3, 2)?).ok()?;
            let pointers = match kind {
                TABLE_LEAF => header + 8,
                TABLE_INTERIOR => {
                    open.push(unsigned(&page, header + 8, 4)?);
                    header + 12
                }
                _ => return None,
            };
            for cell in 0..cells {
                let start = usize::try_from(unsigned(&page, pointers + 2 * cell, 2)?).ok()?;
                if kind == TABLE_LEAF {
                    rows.push(row(page.get(start..)?)?);
                } else {
                    open.push(unsigned(&page, start, 4)?);
                }
            }
        }
        Some(rows)
    }

    /// Pages are counted from 1.
    fn page(&mut self, number: i64) -> Option<Vec<u8>> {
        let index = u64::try_from(number).ok()?.checked_sub(1)?;
        let start = index.checked_mul(u64::try_from(self.size_bytes).ok()?)?;
        self.file.seek(SeekFrom::Start(start)).ok()?;
        let mut page = vec![0; self.size_bytes];
        self.file.read_exact(&mut page).ok()?;
        Some(page)
    }
}

/// Reads the cell of a leaf: its size, the number of the row, the types of all columns, their values.
fn row(cell: &[u8]) -> Option<Vec<Value>> {
    let (_size, rest) = variable(cell)?;
    let (_number, record) = variable(rest)?;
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
            _ => (kind - 12) / 2,
        };
        let end = start.checked_add(usize::try_from(length).ok()?)?;
        values.push(match kind {
            8 | 9 => Value::Number(kind - 8),
            1..=6 => unsigned(record, start, end - start).map_or(Value::Other, Value::Number),
            13.. if kind % 2 == 1 => record
                .get(start..end)
                .and_then(|text| String::from_utf8(text.to_vec()).ok())
                .map_or(Value::Other, Value::Text),
            _ => Value::Other,
        });
        start = end;
    }
    Some(values)
}

/// A number of up to 9 bytes. All but the last one have their highest bit set.
fn variable(bytes: &[u8]) -> Option<(i64, &[u8])> {
    let mut number = 0;
    for (index, byte) in bytes.iter().enumerate().take(8) {
        number = number << 7 | i64::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some((number, bytes.get(index + 1..)?));
        }
    }
    // Only negative numbers need the ninth byte, and there are none here.
    None
}

fn unsigned(bytes: &[u8], start: usize, length: usize) -> Option<i64> {
    let bytes = bytes.get(start..start.checked_add(length)?)?;
    Some(
        bytes
            .iter()
            .fold(0, |number, byte| number << 8 | i64::from(*byte)),
    )
}
