//! Writes a run to a file to share or feed into other tools.

mod csv;
mod har;
mod html;
mod json;
mod junit;

use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::PathBuf,
};

use apivo_local::RunPart;
use serde::Deserialize;
use ts_rs::TS;

use super::{
    past::{each_row, opened},
    result::{Detail, OpenedRun, RunItemInfo, RunRow},
};
use crate::{ApiError, ctx::Ctx};

pub(super) use json::{EARLIER_FORMAT, FORMAT, Kept, Whole};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum RunFormat {
    /// Everything, reimportable into the app.
    Json,
    Junit,
    Html,
    Csv,
    Har,
}

#[derive(Deserialize, TS)]
pub(super) struct ExportRun {
    run: i64,
    format: RunFormat,
    path: PathBuf,
}

pub(super) async fn export(ctx: Ctx, params: ExportRun) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| {
        let ExportRun { run, format, path } = params;
        let source = Source {
            ctx,
            run: opened(ctx, run)?,
        };
        let failed = |error: io::Error| {
            ApiError::refused(format!("could not write {}: {error}", path.display()))
        };
        // Writes beside the file then renames, so a failure midway keeps the old file.
        let home = path.parent().unwrap_or(&path);
        let mut file = tempfile::NamedTempFile::new_in(home).map_err(failed)?;
        let mut out = BufWriter::new(file.as_file_mut());
        match format {
            RunFormat::Json => json::write(&source, &mut out),
            RunFormat::Junit => junit::write(&source, &mut out),
            RunFormat::Html => html::write(&source, &mut out),
            RunFormat::Csv => csv::write(&source, &mut out),
            RunFormat::Har => har::write(&source, &mut out),
        }
        .and_then(|()| Ok(out.flush()?))
        .map_err(|error| match error {
            Problem::Write(error) => failed(error),
            Problem::Read(error) => error,
        })?;
        drop(out);
        share(file.as_file()).map_err(failed)?;
        file.persist(&path).map_err(|error| failed(error.error))?;
        Ok(())
    })
    .await
}

/// Temporary files are readable only by the owner, while reports are for others.
fn share(file: &File) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}

enum Problem {
    Read(ApiError),
    Write(io::Error),
}

impl From<ApiError> for Problem {
    fn from(error: ApiError) -> Self {
        Self::Read(error)
    }
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Write(error)
    }
}

impl From<serde_json::Error> for Problem {
    fn from(error: serde_json::Error) -> Self {
        Self::Write(error.into())
    }
}

type Written = Result<(), Problem>;

struct Source<'a> {
    ctx: &'a Ctx,
    run: OpenedRun,
}

/// A finished request, read in full.
struct One<'a> {
    row: RunRow,
    info: &'a RunItemInfo,
    detail: Detail,
    body: Option<Vec<u8>>,
}

impl Source<'_> {
    /// Read one request at a time, since a whole run may not fit in memory.
    fn each(&self, mut work: impl FnMut(One<'_>) -> Written) -> Written {
        let nameless = RunItemInfo::default();
        let mut result = Ok(());
        each_row(self.ctx, self.run.entry.id, |row| {
            if result.is_err() {
                return;
            }
            result = self.one(row, &nameless).and_then(&mut work);
        })?;
        result
    }

    fn one<'b>(&'b self, row: RunRow, nameless: &'b RunItemInfo) -> Result<One<'b>, Problem> {
        let part = self.ctx.db().run_item(self.run.entry.id, row.seq);
        let part = part.map_err(ApiError::from)?.unwrap_or(RunPart {
            detail: b"{}".to_vec(),
            body: None,
        });
        Ok(One {
            info: self.run.items.get(row.item as usize).unwrap_or(nameless),
            detail: serde_json::from_slice(&part.detail).map_err(ApiError::from)?,
            body: part.body,
            row,
        })
    }
}

/// Times in Unix milliseconds.
fn iso(at: i64) -> String {
    let since = std::time::Duration::from_millis(at.max(0) as u64);
    apivo_report::iso(std::time::UNIX_EPOCH + since)
}
