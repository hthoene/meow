//! Reads the tables of SQLite databases that belong to someone else, such as Chromium or another
//! browser.
//!
//! The format of these files never changes (<https://sqlite.org/fileformat2.html>). SQLite itself wants
//! to lock a database, which fails while another program uses it, so it would need a copy on the disk.
//! This only reads: it takes no locks, writes nothing and expects any kind of damage.

mod cell;
mod columns;
mod log;
#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    io,
    ops::ControlFlow,
};

use thiserror::Error;

use self::{
    cell::{Payload, unsigned, variable},
    columns::Columns,
    log::Log,
};

const MAGIC: &[u8; 16] = b"SQLite format 3\0";
/// The first page starts with a header for the whole file.
const HEADER_BYTES: usize = 100;
const UTF_8: u64 = 1;
const INDEX_INTERIOR: u8 = 0x02;
const TABLE_INTERIOR: u8 = 0x05;
const INDEX_LEAF: u8 = 0x0a;
const TABLE_LEAF: u8 = 0x0d;
/// Nobody types more than this. Larger rows are skipped.
const MAX_ROW_BYTES: usize = 16 * 1024 * 1024;

/// Why a database cannot be read.
#[derive(Debug, Error)]
pub enum Error {
    #[error("the database cannot be read")]
    Read(#[from] io::Error),
    #[error("the file is no database or is damaged")]
    Damaged,
}

/// The bytes of a file.
pub trait Source {
    /// Fewer bytes than `length` mean that the file ends there.
    fn read(&self, start: u64, length: usize) -> io::Result<Vec<u8>>;
}

/// A value in a row.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Number(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Value {
    pub fn number(&self) -> Option<i64> {
        match self {
            Self::Number(number) => Some(*number),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// Whether the beginning of a file is the one of a database.
pub fn is_database(start: &[u8]) -> bool {
    start.starts_with(MAGIC)
}

/// An open database, as it was after the last change that was complete.
#[derive(Debug)]
pub struct Database<S> {
    source: S,
    log: Log,
    page_bytes: usize,
    /// What is left of a page for its content.
    usable_bytes: usize,
    tables: HashMap<String, Table>,
}

#[derive(Debug)]
struct Table {
    root: u64,
    columns: Columns,
}

impl<S: Source> Database<S> {
    /// `log` is the content of the file with `-wal` at the end, which has the newest pages. Empty if there
    /// is none.
    pub fn open(source: S, log: Vec<u8>) -> Result<Self, Error> {
        let header = source.read(0, HEADER_BYTES)?;
        let number = |start, length| unsigned(&header, start, length).ok_or(Error::Damaged);
        let page_bytes = match number(16, 2)? {
            1 => 65536,
            size => usize::try_from(size).map_err(|_| Error::Damaged)?,
        };
        let reserved_bytes = usize::try_from(number(20, 1)?).map_err(|_| Error::Damaged)?;
        let is_valid = is_database(&header)
            && page_bytes >= 512
            && page_bytes.is_power_of_two()
            // An empty database has no encoding yet.
            && matches!(number(56, 4)?, 0 | UTF_8);
        if !is_valid {
            return Err(Error::Damaged);
        }
        let log = Log::new(log, page_bytes);
        let mut database = Self {
            source,
            log,
            page_bytes,
            usable_bytes: page_bytes - reserved_bytes,
            tables: HashMap::new(),
        };
        database.tables = database.read_tables()?;
        Ok(database)
    }

    pub fn has_table(&self, table: &str) -> bool {
        self.tables.contains_key(table)
    }

    /// Calls `each` with these columns of all rows, in the order of the table. Columns that this version
    /// of the table does not have yet are [`Value::Null`], and rows that cannot be read are left out.
    pub fn read<const N: usize>(
        &self,
        table: &str,
        columns: [&str; N],
        mut each: impl FnMut([Value; N]) -> ControlFlow<()>,
    ) -> Result<(), Error> {
        let table = self.tables.get(table).ok_or(Error::Damaged)?;
        let positions = columns.map(|name| table.columns.position(name));
        self.walk(table.root, |number, mut values| {
            each(positions.map(|position| {
                let Some(position) = position else {
                    return Value::Null;
                };
                match values.get_mut(position) {
                    // The number of the row stands for itself.
                    Some(Value::Null) if table.columns.is_row_number(position) => {
                        Value::Number(number)
                    }
                    Some(value) => std::mem::replace(value, Value::Null),
                    None => Value::Null,
                }
            }))
        })
    }

    fn read_tables(&self) -> Result<HashMap<String, Table>, Error> {
        let mut tables = HashMap::new();
        self.walk(1, |_, values| {
            if let [
                Value::Text(kind),
                Value::Text(name),
                _,
                Value::Number(root),
                Value::Text(sql),
            ] = &values[..]
                && kind == "table"
                && let Ok(root) = u64::try_from(*root)
            {
                let columns = Columns::parse(sql);
                tables.insert(name.clone(), Table { root, columns });
            }
            ControlFlow::Continue(())
        })?;
        Ok(tables)
    }

    /// Goes through the tree that starts at the page `root`, with the number and the values of each row.
    fn walk(
        &self,
        root: u64,
        mut each: impl FnMut(i64, Vec<Value>) -> ControlFlow<()>,
    ) -> Result<(), Error> {
        let mut open = vec![root];
        let mut known = HashSet::new();
        while let Some(number) = open.pop() {
            // Pages of a damaged file can point to each other.
            if !known.insert(number) {
                return Err(Error::Damaged);
            }
            let page = self.page(number)?;
            let header = if number == 1 { HEADER_BYTES } else { 0 };
            let kind = *page.get(header).ok_or(Error::Damaged)?;
            let number = |start, length| unsigned(&page, start, length).ok_or(Error::Damaged);
            let is_interior = matches!(kind, TABLE_INTERIOR | INDEX_INTERIOR);
            if !is_interior && !matches!(kind, TABLE_LEAF | INDEX_LEAF) {
                return Err(Error::Damaged);
            }
            let first = header + if is_interior { 12 } else { 8 };
            let mut children = Vec::new();
            for cell in 0..to_size(number(header + 3, 2)?)? {
                let start = to_size(number(first + 2 * cell, 2)?)?;
                let content = page.get(start..).ok_or(Error::Damaged)?;
                let content = if is_interior {
                    children.push(number(start, 4)?);
                    content.get(4..).ok_or(Error::Damaged)?
                } else {
                    content
                };
                if kind != TABLE_INTERIOR
                    && let Some((row, values)) = self.row(content, kind == TABLE_LEAF)
                    && each(row, values).is_break()
                {
                    return Ok(());
                }
            }
            if is_interior {
                children.push(number(header + 8, 4)?);
            }
            open.extend(children.into_iter().rev());
        }
        Ok(())
    }

    /// Reads a row from its cell. None if it is damaged or too large.
    fn row(&self, cell: &[u8], is_table: bool) -> Option<(i64, Vec<Value>)> {
        let (size, rest) = variable(cell)?;
        let size = usize::try_from(size).ok()?;
        let (number, rest) = if is_table { variable(rest)? } else { (0, rest) };
        if size > MAX_ROW_BYTES {
            return None;
        }
        let payload = Payload::new(rest, size, self.usable_bytes, is_table)?;
        let mut record = payload.local.to_vec();
        let mut next = payload.next;
        while record.len() < size {
            let page = self.page(next?).ok()?;
            let part = page.get(4..self.usable_bytes)?;
            let missing = size - record.len();
            record.extend_from_slice(part.get(..missing).unwrap_or(part));
            next = unsigned(&page, 0, 4);
        }
        Some((number, cell::values(&record)?))
    }

    /// Pages are counted from 1.
    fn page(&self, number: u64) -> Result<Vec<u8>, Error> {
        if let Some(page) = self.log.page(number) {
            return Ok(page.to_vec());
        }
        let index = number.checked_sub(1).ok_or(Error::Damaged)?;
        let page_bytes = u64::try_from(self.page_bytes).map_err(|_| Error::Damaged)?;
        let start = index.checked_mul(page_bytes).ok_or(Error::Damaged)?;
        let page = self.source.read(start, self.page_bytes)?;
        if page.len() == self.page_bytes {
            Ok(page)
        } else {
            Err(Error::Damaged)
        }
    }
}

fn to_size(number: u64) -> Result<usize, Error> {
    usize::try_from(number).map_err(|_| Error::Damaged)
}
