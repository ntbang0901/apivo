use std::fmt::Write;

use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::{
    CodePointMapData,
    props::{GeneralCategory, GeneralCategoryGroup},
};
use percent_encoding::percent_decode_str;
use rusqlite::{Transaction, params, types::Value};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::DbError;

const PAGE: u32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HistoryOutcome {
    /// Status below 400.
    Success,
    ClientError,
    ServerError,
    /// No response received, including sends the user canceled.
    NoResponse,
}

#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub struct HistoryFilter {
    /// Words that must appear in the name or URL, ignoring case and accents.
    pub text: Option<String>,
    pub method: Option<String>,
    pub outcome: Option<HistoryOutcome>,
    pub kept: Option<bool>,
    pub item: Option<String>,
    /// Collection or folder ID: only requests inside it.
    pub within: Option<String>,
    /// The requests inside `within`, filled in by whoever knows the request tree.
    #[serde(skip)]
    #[ts(skip)]
    pub items: Option<Vec<String>>,
    /// Only rows older than this one, for loading more while scrolling.
    pub before: Option<i64>,
    pub limit: Option<u32>,
}

impl HistoryFilter {
    /// The SQL selecting matching row IDs, newest first, and its values.
    pub(super) fn sql(&self, workspace: &str) -> Result<(String, Vec<Value>), DbError> {
        let mut sql =
            "SELECT id FROM history WHERE removed_at IS NULL AND workspace = ?".to_owned();
        let mut values: Vec<Value> = vec![workspace.to_owned().into()];
        let mut need = |rule: &str, value: Option<Value>| {
            let _ = write!(sql, " AND {rule}");
            values.extend(value);
        };
        if let Some(before) = self.before {
            need("id < ?", Some(before.into()));
        }
        if let Some(item) = &self.item {
            need("item = ?", Some(item.clone().into()));
        }
        if let Some(items) = &self.items {
            let items = serde_json::to_string(items)?;
            need(
                "item IN (SELECT value FROM json_each(?))",
                Some(items.into()),
            );
        }
        if let Some(method) = &self.method {
            need("method = ?", Some(method.clone().into()));
        }
        if let Some(kept) = self.kept {
            need("kept = ?", Some(kept.into()));
        }
        match self.outcome {
            Some(HistoryOutcome::Success) => need("status < 400", None),
            Some(HistoryOutcome::ClientError) => need("status BETWEEN 400 AND 499", None),
            Some(HistoryOutcome::ServerError) => need("status >= 500", None),
            Some(HistoryOutcome::NoResponse) => need("status IS NULL", None),
            None => {}
        }
        for word in fold(self.text.as_deref().unwrap_or_default()).split_whitespace() {
            need("instr(folded, ?)", Some(word.to_owned().into()));
        }
        sql += " ORDER BY id DESC LIMIT ?";
        values.push(self.limit.unwrap_or(PAGE).into());
        Ok((sql, values))
    }
}

/// Lowercases and strips accents. Must give the same result as the UI's `fold`.
pub fn fold(text: &str) -> String {
    let categories = CodePointMapData::<GeneralCategory>::new();
    let is_mark = |c: &char| GeneralCategoryGroup::Mark.contains(categories.get(*c));
    DecomposingNormalizerBorrowed::new_nfd()
        .normalize_iter(text.chars())
        .filter(|c| !is_mark(c))
        .map(|c| if matches!(c, 'đ' | 'Đ') { 'd' } else { c })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Search text of one row. The address also gets a readable copy, since "/café" travels as
/// "/caf%C3%A9".
pub(super) fn searchable(name: &str, url: &str) -> String {
    let readable = percent_decode_str(url).decode_utf8_lossy();
    let mut text = format!("{name}\n{url}");
    if readable != url {
        let _ = write!(text, "\n{readable}");
    }
    fold(&text)
}

/// Fills the search text of rows older than this column.
pub(crate) fn fold_old_rows(change: &Transaction<'_>) -> Result<(), DbError> {
    let mut old = change.prepare("SELECT id, name, url FROM history WHERE folded = ''")?;
    let mut write = change.prepare("UPDATE history SET folded = ?2 WHERE id = ?1")?;
    let mut rows = old.query([])?;
    while let Some(row) = rows.next()? {
        let (id, name, url): (i64, String, String) = (row.get(0)?, row.get(1)?, row.get(2)?);
        write.execute(params![id, searchable(&name, &url)])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_drops_case_and_every_kind_of_mark() {
        assert_eq!(fold("Đăng NHẬP khách"), "dang nhap khach");
        // The same text with combining marks, as macOS writes file names.
        assert_eq!(fold("Kha\u{301}ch"), "khach");
        assert_eq!(fold("Ünïcode 日本 🚀"), "unicode 日本 🚀");
    }

    #[test]
    fn addresses_are_searchable_the_way_people_read_them() {
        let text = searchable("Lấy", "https://a.test/kh%C3%A1ch%20h%C3%A0ng?tl=50%25");
        for part in ["lay", "/khach hang", "kh%c3%a1ch", "tl=50%"] {
            assert!(text.contains(part), "{part}");
        }
        // Broken encoding still leaves the rest searchable.
        assert!(searchable("", "/a%zz%ff/b").contains("/b"));
    }
}
