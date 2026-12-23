//! Finds the columns in the text that created a table.
//!
//! Every version of a program may have added some, so their positions are not known in advance.

/// Begin what follows after the columns.
const CONSTRAINTS: [&str; 5] = ["constraint", "primary", "unique", "check", "foreign"];

#[derive(Debug, Default)]
pub(super) struct Columns {
    /// In lower case.
    names: Vec<String>,
    /// The column that is another name for the number of the row, which is not stored twice.
    row_number: Option<usize>,
}

impl Columns {
    /// `sql` is `CREATE TABLE name (…)`.
    pub(super) fn parse(sql: &str) -> Self {
        let mut columns = Self::default();
        for definition in definitions(sql) {
            let (name, rest) = split_name(definition.trim());
            let name = name.to_lowercase();
            if CONSTRAINTS.contains(&&*name) {
                break;
            }
            let rest = rest.to_lowercase();
            let mut words = rest.split_whitespace();
            if words.next() == Some("integer") && rest.contains("primary key") {
                columns.row_number = Some(columns.names.len());
            }
            columns.names.push(name);
        }
        columns
    }

    pub(super) fn position(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|known| known == name)
    }

    pub(super) fn is_row_number(&self, position: usize) -> bool {
        self.row_number == Some(position)
    }
}

/// What stands between the outer brackets, separated by commas.
fn definitions(sql: &str) -> Vec<&str> {
    let mut depth = 0;
    let mut quote = None;
    let mut start = 0;
    let mut found = Vec::new();
    for (position, character) in sql.char_indices() {
        if let Some(end) = quote {
            if character == end {
                quote = None;
            }
            continue;
        }
        let is_end = (character == ',' || character == ')') && depth == 1;
        if is_end {
            found.extend(sql.get(start..position));
            start = position + 1;
        }
        match character {
            '"' | '\'' | '`' => quote = Some(character),
            '[' => quote = Some(']'),
            '(' => {
                depth += 1;
                if depth == 1 {
                    start = position + 1;
                }
            }
            ')' => depth -= 1,
            _ => {}
        }
        if is_end && depth == 0 {
            break;
        }
    }
    found
}

/// Separates the name of a column, which can be in quotes.
fn split_name(definition: &str) -> (&str, &str) {
    let mut characters = definition.chars();
    let end = match characters.next() {
        Some('[') => Some(']'),
        Some(quote @ ('"' | '\'' | '`')) => Some(quote),
        _ => None,
    };
    let parts = match end {
        Some(end) => characters.as_str().split_once(end),
        None => definition.split_once(char::is_whitespace),
    };
    parts.unwrap_or((definition, ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_columns_whatever_their_definition_contains() {
        let columns = Columns::parse(
            "CREATE TABLE \"a(b\" (id INTEGER PRIMARY KEY, [url] LONGVARCHAR DEFAULT 'a,b)',\n\
             \"visit count\" INTEGER DEFAULT (max(1, 2)) NOT NULL, last, PRIMARY KEY (x, y))",
        );
        assert_eq!(columns.names, ["id", "url", "visit count", "last"]);
        assert!(columns.is_row_number(0) && !columns.is_row_number(1));
        assert!(Columns::parse("CREATE TABLE a AS").names.is_empty());
    }
}
