//! Work done on SQL text: tokenizing, filling placeholders, renaming sources, formatting. One shared tokenizer,
//! so that a `{{x}}` or a `;` inside a string or a comment is not misread.

mod format;
mod params;
mod scan;

#[cfg(test)]
mod tests;

pub use format::format;
pub use params::{Bound, bind, bind_as_written, placeholders};
pub use scan::{Dialect, Token, TokenKind, mentioned, rename, scan};

/// A table or column name in double quotes, valid for any text.
pub fn quote_name(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Words SQLite does not allow bare as a table or column name. The UI keeps an identical copy.
const RESERVED: &[&str] = &[
    "add",
    "all",
    "alter",
    "and",
    "as",
    "autoincrement",
    "between",
    "case",
    "cast",
    "check",
    "collate",
    "commit",
    "constraint",
    "create",
    "current_date",
    "current_time",
    "current_timestamp",
    "default",
    "deferrable",
    "delete",
    "distinct",
    "drop",
    "else",
    "escape",
    "except",
    "exists",
    "foreign",
    "from",
    "group",
    "having",
    "in",
    "index",
    "insert",
    "intersect",
    "into",
    "is",
    "isnull",
    "join",
    "limit",
    "not",
    "nothing",
    "notnull",
    "null",
    "on",
    "or",
    "order",
    "primary",
    "raise",
    "references",
    "returning",
    "select",
    "set",
    "table",
    "then",
    "to",
    "transaction",
    "union",
    "unique",
    "update",
    "using",
    "values",
    "when",
    "where",
];

pub(crate) fn reserved(word: &str) -> bool {
    RESERVED.contains(&word.to_ascii_lowercase().as_str())
}

/// Leading keywords of statements that change data or structure. A misspelled statement is left to SQLite to report as a
/// syntax error rather than being said to change data.
const WRITES: &[&str] = &[
    "alter",
    "analyze",
    "attach",
    "begin",
    "call",
    "commit",
    "copy",
    "create",
    "delete",
    "detach",
    "drop",
    "end",
    "exec",
    "execute",
    "explain",
    "grant",
    "insert",
    "merge",
    "pragma",
    "reindex",
    "release",
    "replace",
    "revoke",
    "rollback",
    "savepoint",
    "set",
    "truncate",
    "update",
    "upsert",
    "vacuum",
];

pub(crate) const READ_ONLY: &str = "datasets are read-only, this statement would change data";

/// Allow exactly one read statement.
pub(crate) fn only_reads(sql: &str) -> Result<(), crate::Trouble> {
    let tokens = scan(sql, Dialect::Sqlite);
    let mut words = tokens
        .iter()
        .filter(|token| !matches!(token.kind, TokenKind::Space | TokenKind::Comment));
    let Some(first) = words.next() else {
        return Err(crate::Trouble::sql("there is no SQL query to run"));
    };
    let head = sql[first.start..first.end].to_ascii_lowercase();
    if WRITES.contains(&head.as_str()) {
        return Err(crate::Trouble::refused(READ_ONLY));
    }
    let mut ended = first.kind == TokenKind::Semicolon;
    for token in words {
        if token.kind == TokenKind::Semicolon {
            ended = true;
        } else if ended {
            let mut trouble = crate::Trouble::refused("only one SQL statement can run at a time");
            trouble.at = Some(sql[..token.start].chars().count());
            return Err(trouble);
        }
    }
    Ok(())
}
