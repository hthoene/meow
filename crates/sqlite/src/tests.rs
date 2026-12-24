//! Databases that SQLite 3 wrote, one of them while its log still had changes.

use super::*;

const DATABASE: &[u8] = include_bytes!("../fixtures/log.db");
const LOG: &[u8] = include_bytes!("../fixtures/log.db-wal");

struct Bytes(Vec<u8>);

impl Source for Bytes {
    fn read(&self, start: u64, length: usize) -> io::Result<Vec<u8>> {
        let start = usize::try_from(start).unwrap().min(self.0.len());
        let end = (start + length).min(self.0.len());
        Ok(self.0[start..end].to_vec())
    }
}

fn open(content: &[u8], log: &[u8]) -> Result<Database<Bytes>, Error> {
    Database::open(Bytes(content.to_vec()), log.to_vec())
}

fn rows<const N: usize>(
    database: &Database<Bytes>,
    table: &str,
    columns: [&str; N],
) -> Vec<[Value; N]> {
    let mut rows = Vec::new();
    let read = database.read(table, columns, |row| {
        rows.push(row);
        ControlFlow::Continue(())
    });
    read.unwrap();
    rows
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

#[test]
fn a_change_in_the_log_replaces_what_the_file_says() {
    let columns = ["id", "name", "size", "added"];
    let before = rows(&open(DATABASE, &[]).unwrap(), "items", columns);
    assert_eq!(before.len(), 200);
    let second = [
        Value::Number(2),
        text("item 1"),
        Value::Real(0.5),
        Value::Null,
    ];
    assert_eq!(before[1], second);

    let after = rows(&open(DATABASE, LOG).unwrap(), "items", columns);
    assert_eq!(after.len(), 201);
    assert_eq!(after[0][1], text("changed"));
    let new = [
        Value::Number(201),
        text("new"),
        Value::Real(1.5),
        Value::Number(7),
    ];
    assert_eq!(after[200], new);
}

#[test]
fn an_unfinished_change_in_the_log_does_not_count() {
    let database = open(DATABASE, &LOG[..LOG.len() - 1]).unwrap();
    assert_eq!(rows(&database, "items", ["name"])[0], [text("item 0")]);
    let mut damaged = LOG.to_vec();
    damaged[60] ^= 1;
    let database = open(DATABASE, &damaged).unwrap();
    assert_eq!(rows(&database, "items", ["name"])[0], [text("item 0")]);
}

#[test]
fn long_texts_and_tables_without_row_numbers_are_complete() {
    let database = open(DATABASE, &[]).unwrap();
    let texts = [
        [text(&"x".repeat(3000)), Value::Number(-5)],
        [text(&"é".repeat(700)), Value::Number(1 << 40)],
        [text(""), Value::Null],
    ];
    assert_eq!(rows(&database, "texts", ["content", "number"]), texts);
    let mut pairs = rows(&database, "pairs", ["one", "two"]);
    pairs.sort_by_key(|[one, _]| one.number());
    let expected = (0..300).map(|one| [Value::Number(one), Value::Number(one * one)]);
    assert!(pairs.into_iter().eq(expected));
}

#[test]
fn damage_never_does_more_than_lose_rows() {
    assert!(matches!(open(b"no database", &[]), Err(Error::Damaged)));
    // No multiple of the page size, so that every part of a page gets its turn.
    for position in (0..DATABASE.len()).step_by(29) {
        let mut content = DATABASE.to_vec();
        content[position] = !content[position];
        if position % 2 == 0 {
            content.truncate(position + 512);
        }
        let Ok(database) = open(&content, &[]) else {
            continue;
        };
        for table in ["items", "texts", "pairs"] {
            // Only has to come to an end.
            let _ = database.read(table, ["id", "name"], |_| ControlFlow::Continue(()));
        }
    }
}
