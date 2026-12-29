// SPDX-License-Identifier: GPL-3.0-only
//! The table of `--data`: tab-separated values with the names of the columns in the first line
//! (FR-EXT-09, Q-225).

use std::path::{Path, PathBuf};

/// `--data <file>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataFile {
    /// The file, `-` for stdin.
    pub path: PathBuf,
    /// Its content; `None`: not read yet.
    pub table: Option<Table>,
}

/// The columns and rows of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The names of the columns, at least one.
    pub columns: Vec<String>,
    /// The rows, at least one, each with a cell per column.
    pub rows: Vec<Row>,
}

/// A row of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Number of the line in the file, from 1.
    pub line: usize,
    /// The cells.
    pub cells: Vec<String>,
}

/// A table that cannot be used (FR-EXT-09).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DataError {
    /// Missing or unreadable.
    #[error("could not read data file '{}'", .0.display())]
    Read(PathBuf),
    /// Not UTF-8.
    #[error("data file '{}' is not valid UTF-8", .0.display())]
    NotUtf8(PathBuf),
    /// Nothing after the names of the columns.
    #[error("data file '{}' has no rows; its first line names the columns", .0.display())]
    NoRows(PathBuf),
    /// A column without a name; its number from 1.
    #[error("data file '{}': column {column} has no name", .path.display())]
    EmptyColumn {
        /// The file.
        path: PathBuf,
        /// Number of the column, from 1.
        column: usize,
    },
    /// Two columns with the same name.
    #[error("data file '{}': column '{name}' is repeated", .path.display())]
    RepeatedColumn {
        /// The file.
        path: PathBuf,
        /// The name.
        name: String,
    },
    /// `{` or `}` in the name of a column.
    #[error("data file '{}': column name '{name}' contains a brace", .path.display())]
    BraceInColumn {
        /// The file.
        path: PathBuf,
        /// The name.
        name: String,
    },
    /// A row with another number of cells than columns.
    #[error("data file '{}', line {line}: number of cells is {cells} instead of {columns}", .path.display())]
    Cells {
        /// The file.
        path: PathBuf,
        /// Number of the line, from 1.
        line: usize,
        /// Cells of the row.
        cells: usize,
        /// Number of columns.
        columns: usize,
    },
}

impl Table {
    /// The table in the `bytes` of the file `path`. Lines end with LF or CRLF, empty ones are
    /// skipped, a byte order mark is removed.
    ///
    /// # Errors
    /// [`DataError`].
    pub fn parse(path: &Path, bytes: Vec<u8>) -> Result<Self, DataError> {
        let path = || path.to_owned();
        let text = String::from_utf8(bytes).map_err(|_| DataError::NotUtf8(path()))?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let cells = |line: &str| line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        let mut lines = (1..).zip(text.lines());
        let Some((_, header)) = lines.next() else {
            return Err(DataError::NoRows(path()));
        };
        let columns = cells(header);
        for (index, name) in columns.iter().enumerate() {
            let (path, name) = (path(), name.clone());
            if name.is_empty() {
                let column = index + 1;
                return Err(DataError::EmptyColumn { path, column });
            }
            if name.contains(['{', '}']) {
                return Err(DataError::BraceInColumn { path, name });
            }
            if columns.iter().take(index).any(|other| *other == name) {
                return Err(DataError::RepeatedColumn { path, name });
            }
        }
        let mut rows = Vec::new();
        for (line, text) in lines.filter(|(_, text)| !text.is_empty()) {
            let cells = cells(text);
            if cells.len() != columns.len() {
                return Err(DataError::Cells {
                    path: path(),
                    line,
                    cells: cells.len(),
                    columns: columns.len(),
                });
            }
            rows.push(Row { line, cells });
        }
        if rows.is_empty() {
            return Err(DataError::NoRows(path()));
        }
        Ok(Self { columns, rows })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn parse(text: &str) -> Result<Table, String> {
        Table::parse(Path::new("a.tsv"), text.into()).map_err(|error| error.to_string())
    }

    #[test]
    fn fr_ext_09_table() {
        let table = parse("\u{feff}name\tIP address\r\n\r\nweb\t10.0.0.1\r\n\"a\"\t\n").unwrap();
        assert_eq!(table.columns, ["name", "IP address"]);
        let rows: Vec<_> = table
            .rows
            .iter()
            .map(|row| (row.line, &row.cells[..]))
            .collect();
        assert_eq!(
            rows,
            [
                (3, &["web".to_owned(), "10.0.0.1".to_owned()][..]),
                (4, &["\"a\"".to_owned(), String::new()][..]),
            ]
        );
    }

    #[test]
    fn fr_ext_09_invalid_tables() {
        let no_rows = "data file 'a.tsv' has no rows; its first line names the columns";
        for (text, error) in [
            ("", no_rows),
            ("a\tb\n\n", no_rows),
            ("a\t\tb\n1\t2\t3", "data file 'a.tsv': column 2 has no name"),
            ("\na\n", "data file 'a.tsv': column 1 has no name"),
            (
                "a\tA\ta\n1\t2\t3",
                "data file 'a.tsv': column 'a' is repeated",
            ),
            (
                "{a}\n1",
                "data file 'a.tsv': column name '{a}' contains a brace",
            ),
            (
                "a\tb\n1\t2\n\n1\n",
                "data file 'a.tsv', line 4: number of cells is 1 instead of 2",
            ),
        ] {
            assert_eq!(parse(text).unwrap_err(), error, "{text:?}");
        }
        assert_eq!(
            Table::parse(Path::new("b"), vec![0xff]),
            Err(DataError::NotUtf8("b".into()))
        );
    }

    #[test]
    fn fr_ext_09_no_panic() {
        proptest!(|(bytes in proptest::collection::vec(any::<u8>(), 0..40), text in "[ab{}\t\r\n]{0,30}")| {
            for bytes in [bytes, text.into_bytes()] {
                if let Ok(table) = Table::parse(Path::new("a"), bytes) {
                    prop_assert!(table.rows.iter().all(|row| row.cells.len() == table.columns.len()));
                }
            }
        });
    }
}
