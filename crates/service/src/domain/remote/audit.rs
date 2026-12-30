//! A server's audit log: reading it page by page and saving it to a file.

use std::path::PathBuf;

use apivo_remote::Remote;
use apivo_wire::AuditLine;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{account::signed, encode, failure};
use crate::{ApiError, ctx::Ctx, route::Route};

/// As many as one screenful of scrolling needs.
const PAGE: usize = 200;
/// The most the server gives at once.
const EXPORT_PAGE: usize = 10_000;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.audit", read),
        Route::new("remote.exportAudit", export),
    ]
}

#[derive(Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct AuditFilter {
    actor: Option<String>,
    act: Option<String>,
    /// Milliseconds since 1970.
    #[ts(optional, type = "number")]
    from: Option<i64>,
    #[ts(optional, type = "number")]
    to: Option<i64>,
}

impl AuditFilter {
    fn query(&self, before: Option<i64>, limit: usize) -> String {
        let mut query = format!("limit={limit}");
        for (name, value) in [("actor", &self.actor), ("act", &self.act)] {
            if let Some(value) = value.as_deref().filter(|value| !value.is_empty()) {
                query += &format!("&{name}={}", encode(value));
            }
        }
        for (name, value) in [("from", self.from), ("to", self.to), ("before", before)] {
            if let Some(value) = value {
                query += &format!("&{name}={value}");
            }
        }
        query
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadAudit {
    server: String,
    #[serde(default)]
    filter: Option<AuditFilter>,
    /// Only rows older than this one.
    #[ts(optional, type = "number")]
    before: Option<i64>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct AuditPage {
    lines: Vec<AuditLine>,
    /// Pass as `before` for the next page. `null` at the end of the log.
    #[ts(type = "number | null")]
    next: Option<i64>,
}

async fn page(
    remote: &Remote,
    filter: &AuditFilter,
    before: Option<i64>,
    limit: usize,
) -> Result<AuditPage, ApiError> {
    let path = format!("/api/v1/audit?{}", filter.query(before, limit));
    let lines: Vec<AuditLine> = remote.get(&path).await.map_err(failure)?;
    let next = (lines.len() == limit)
        .then(|| lines.last().map(|line| line.seq))
        .flatten();
    Ok(AuditPage { lines, next })
}

async fn read(ctx: Ctx, params: ReadAudit) -> Result<AuditPage, ApiError> {
    let remote = signed(&ctx, &params.server)?;
    let filter = params.filter.unwrap_or_default();
    page(&remote, &filter, params.before, PAGE).await
}

#[derive(Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum AuditFormat {
    Csv,
    Json,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ExportAudit {
    server: String,
    #[serde(default)]
    filter: Option<AuditFilter>,
    path: String,
    format: AuditFormat,
}

#[derive(Serialize, TS)]
struct Exported {
    #[ts(type = "number")]
    rows: i64,
}

/// Asks for exactly the rows just read: a line written meanwhile must not push the last of them out.
fn same_rows(filter: &AuditFilter, lines: &[AuditLine]) -> String {
    filter.query(lines.first().map(|line| line.seq + 1), lines.len())
}

async fn export(ctx: Ctx, params: ExportAudit) -> Result<Exported, ApiError> {
    let remote = signed(&ctx, &params.server)?;
    let filter = params.filter.unwrap_or_default();
    let mut before = None;
    let mut rows = 0;
    let mut out = String::new();
    let mut lines = vec![];
    loop {
        let found = page(&remote, &filter, before, EXPORT_PAGE).await?;
        rows += found.lines.len();
        match params.format {
            // The server writes the cells: it already keeps a typed name from becoming a formula.
            AuditFormat::Csv if !found.lines.is_empty() => {
                let query = same_rows(&filter, &found.lines);
                let path = format!("/api/v1/audit?format=csv&{query}");
                let text = remote.text(&path).await.map_err(failure)?;
                match out.is_empty() {
                    true => out = text,
                    false => out += text.split_once("\r\n").map_or("", |(_, rows)| rows),
                }
            }
            AuditFormat::Csv => {}
            AuditFormat::Json => lines.extend(found.lines),
        }
        before = found.next;
        if before.is_none() {
            break;
        }
    }
    if let AuditFormat::Json = params.format {
        out = serde_json::to_string_pretty(&lines).map_err(ApiError::internal)?;
    }
    let target = PathBuf::from(&params.path);
    std::fs::write(&target, out).map_err(|error| {
        ApiError::refused(format!("cannot write {}: {error}", target.display()))
    })?;
    Ok(Exported { rows: rows as i64 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_written_between_two_calls_does_not_change_which_rows_are_saved() {
        let line = |seq: i64| -> AuditLine {
            serde_json::from_value(serde_json::json!({
                "seq": seq, "at": 0, "act": "login", "place": "", "allowed": true, "times": 1,
                "detail": null
            }))
            .unwrap()
        };
        let read = [line(50), line(48), line(47)];
        let filter = AuditFilter {
            act: Some("login".into()),
            ..AuditFilter::default()
        };
        assert_eq!(same_rows(&filter, &read), "limit=3&act=login&before=51");
    }
}
