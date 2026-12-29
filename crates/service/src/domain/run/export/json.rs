//! The app's own file, enough to reimport and view as when the run just finished.

use std::io::Write;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{One, Source, Written};
use crate::domain::run::{
    result::{Detail, RunEntry, RunItemInfo, RunRow, RunSetup},
    tally::RunSummary,
};

pub(in crate::domain::run) const FORMAT: &str = "apivo-run";
/// What files exported under the earlier name of the app say.
pub(in crate::domain::run) const EARLIER_FORMAT: &str = "s1post-run";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::domain::run) struct Whole {
    pub format: String,
    pub version: u32,
    pub entry: RunEntry,
    pub setup: RunSetup,
    pub items: Vec<RunItemInfo>,
    pub summary: Option<RunSummary>,
    pub results: Vec<Kept>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::domain::run) struct Kept {
    pub row: RunRow,
    #[serde(flatten)]
    pub detail: Detail,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
}

impl Kept {
    pub fn body(&self) -> Option<Vec<u8>> {
        let text = || self.text.clone().map(String::into_bytes);
        let bytes = self
            .base64
            .as_ref()
            .and_then(|text| STANDARD.decode(text).ok());
        bytes.or_else(text)
    }
}

pub(super) fn write(source: &Source<'_>, out: &mut impl Write) -> Written {
    let run = &source.run;
    let head = serde_json::to_value(Whole {
        format: FORMAT.into(),
        version: 1,
        entry: run.entry.clone(),
        setup: run.setup.clone(),
        items: run.items.clone(),
        summary: run.summary.clone(),
        results: vec![],
    })?;
    let Value::Object(mut head) = head else {
        unreachable!("a struct always becomes an object");
    };
    head.shift_remove("results");
    // Each request is written straight to the file, so the whole file is never in memory.
    let head = serde_json::to_string(&head)?;
    write!(out, "{},\"results\":[", &head[..head.len() - 1])?;
    let mut first = true;
    source.each(|one| {
        if !std::mem::take(&mut first) {
            out.write_all(b",")?;
        }
        out.write_all(b"\n")?;
        Ok(serde_json::to_writer(&mut *out, &kept(one))?)
    })?;
    out.write_all(b"\n]}\n")?;
    Ok(())
}

fn kept(one: One<'_>) -> Kept {
    let (text, base64) = match one.body.map(String::from_utf8) {
        Some(Ok(text)) => (Some(text), None),
        Some(Err(bytes)) => (None, Some(STANDARD.encode(bytes.as_bytes()))),
        None => (None, None),
    };
    Kept {
        row: one.row,
        detail: one.detail,
        text,
        base64,
    }
}
