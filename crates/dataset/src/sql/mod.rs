//! Những việc làm trên chữ SQL: tách từ, đổi chỗ điền, đổi tên nguồn, làm đẹp. Một bộ tách từ
//! dùng chung, để `{{x}}` hay dấu `;` nằm trong chuỗi và chú thích không bị hiểu nhầm.

mod format;
mod params;
mod scan;

#[cfg(test)]
mod tests;

pub use format::format;
pub use params::{Bound, bind, bind_as_written, placeholders};
pub use scan::{Dialect, Token, TokenKind, mentioned, rename, scan};

/// Tên bảng hay cột đặt trong nháy kép, dùng được với mọi chữ.
pub fn quote_name(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Những từ SQLite không cho đứng trơn làm tên bảng hay cột. Giao diện giữ một bản y hệt.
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

/// Từ khóa đầu của những câu sửa dữ liệu hay cấu trúc. Câu sai chính tả thì để SQLite báo lỗi cú
/// pháp, chứ không nói là nó sẽ sửa dữ liệu.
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

pub(crate) const READ_ONLY: &str = "dataset chỉ đọc được, câu này sẽ sửa dữ liệu";

/// Chỉ cho đúng một câu đọc.
pub(crate) fn only_reads(sql: &str) -> Result<(), crate::Trouble> {
    let tokens = scan(sql, Dialect::Sqlite);
    let mut words = tokens
        .iter()
        .filter(|token| !matches!(token.kind, TokenKind::Space | TokenKind::Comment));
    let Some(first) = words.next() else {
        return Err(crate::Trouble::sql("chưa có câu SQL nào để chạy"));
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
            let mut trouble = crate::Trouble::refused("mỗi lần chỉ chạy được một câu SQL");
            trouble.at = Some(sql[..token.start].chars().count());
            return Err(trouble);
        }
    }
    Ok(())
}
