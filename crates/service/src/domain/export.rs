//! Writes workspace data to files: `plan` shows what will be in them, `write` saves to disk, `text`
//! returns content to copy. Nothing modifies the workspace.

mod gather;
mod save;

use std::path::PathBuf;

use apivo_exchange::{
    Chosen, OptionSpec, current_id,
    write::{OmissionNote, Output, Writer, archive, file_stem, writers},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::scan,
    route::{Nothing, Route},
};
use apivo_shared::export::{PlainSecret, SecretsOf};
use gather::{Selected, gather};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("export.formats", formats),
        Route::new("export.plan", plan),
        Route::new("export.write", write),
        Route::new("export.text", text),
    ]
}

/// A writable format and the options the user has when writing.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ExportFormat {
    id: &'static str,
    options: &'static [OptionSpec],
}

async fn formats(_: Ctx, _: Nothing) -> Result<Vec<ExportFormat>, ApiError> {
    let info = |writer: &&dyn Writer| ExportFormat {
        id: writer.id(),
        options: writer.options(),
    };
    Ok(writers().iter().map(info).collect())
}

#[derive(Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct Selection {
    /// IDs of collections, folders, requests and environments (`globals` is the global variables).
    /// Empty means the whole workspace.
    items: Option<Vec<String>>,
    format: String,
    #[ts(optional, type = "Record<string, JsonValue>")]
    options: Option<Map<String, Value>>,
    /// Also writes secret variable values.
    secrets: Option<bool>,
    /// Writes this machine's local values instead of the shared ones.
    local_values: Option<bool>,
}

#[derive(Serialize, TS)]
struct ExportFile {
    name: String,
    size: u32,
}

/// Something left out of the file, or written another way.
#[derive(Serialize, TS)]
struct ExportNote {
    item: String,
    /// Path to the item, such as `Shop / Orders / Create order`.
    name: String,
    note: OmissionNote,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ExportPlan {
    files: Vec<ExportFile>,
    /// Suggested file name: the file itself, or a ZIP of all files.
    file_name: String,
    zip_name: String,
    /// Always a ZIP, never a directory.
    archive: bool,
    /// A single text file, so it can be copied.
    is_text: bool,
    /// Secret variables with a value on this machine, by where they live.
    secrets: Vec<SecretsOf>,
    /// Variables whose local value differs from the shared one.
    local_values: u32,
    /// Passwords and tokens written directly, which would be in the file.
    plain: Vec<PlainSecret>,
    /// The workspace blocks: nothing is exported while secrets are written directly.
    blocked: bool,
    omissions: Vec<ExportNote>,
    /// Names of items with unsaved text. The export takes the saved version.
    unsaved: Vec<String>,
}

struct Built {
    selected: Selected,
    output: Output,
    is_archive: bool,
}

async fn build(ctx: &Ctx, selection: Selection) -> Result<Built, ApiError> {
    let writer = *writers()
        .iter()
        .find(|writer| writer.id() == current_id(&selection.format))
        .ok_or_else(|| ApiError::invalid("there is no such format"))?;
    let options = selection.options.clone().unwrap_or_default();
    let selected = gather(ctx, selection, writer).await?;
    ctx.blocking(move |_| {
        let chosen = Chosen::new(writer.options(), &options);
        let output = writer
            .write(&selected.gathered.export, &chosen)
            .map_err(ApiError::refused)?;
        Ok(Built {
            selected,
            output,
            is_archive: writer.is_archive(),
        })
    })
    .await
}

/// Only what the scanner also recognises blocks, because the rest cannot be moved or ignored.
fn is_blocked(ctx: &Ctx, plain: &[PlainSecret]) -> Result<bool, ApiError> {
    Ok(plain.iter().any(PlainSecret::is_scanned) && scan::blocks(ctx)?)
}

fn refuse_blocked(ctx: &Ctx, built: &Built) -> Result<(), ApiError> {
    if is_blocked(ctx, &built.selected.plain)? {
        return Err(ApiError::refused(
            "this workspace blocks hardcoded secrets. Move the secret to a secret variable or mark \
             it as not a secret, then export again",
        ));
    }
    Ok(())
}

async fn plan(ctx: Ctx, params: Selection) -> Result<ExportPlan, ApiError> {
    let Built {
        selected,
        output,
        is_archive,
    } = build(&ctx, params).await?;
    let Selected {
        gathered,
        plain,
        unsaved,
    } = selected;
    let files: Vec<ExportFile> = output
        .files
        .iter()
        .map(|file| ExportFile {
            name: file.path.clone(),
            size: file.bytes.len().try_into().unwrap_or(u32::MAX),
        })
        .collect();
    let zip_name = format!("{}.zip", file_stem(&gathered.title));
    let single = match files.as_slice() {
        [only] if !is_archive => Some(only.name.clone()),
        _ => None,
    };
    let omissions = gathered
        .left_out
        .iter()
        .chain(&output.omissions)
        .map(|one| {
            let item = gathered.original(&one.item);
            ExportNote {
                name: gathered.path_of(item),
                item: item.to_owned(),
                note: one.note.clone(),
            }
        })
        .collect();
    Ok(ExportPlan {
        blocked: is_blocked(&ctx, &plain)?,
        is_text: single.is_some(),
        file_name: single.unwrap_or_else(|| zip_name.clone()),
        zip_name,
        files,
        archive: is_archive,
        secrets: gathered.secrets,
        local_values: gathered.local_values,
        plain,
        omissions,
        unsaved,
    })
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct WriteExport {
    #[serde(flatten)]
    #[ts(flatten)]
    selection: Selection,
    /// The file to write. For several uncompressed files, the directory holding them.
    path: PathBuf,
    as_zip: Option<bool>,
    /// The user agreed to replace existing files.
    overwrite: Option<bool>,
}

#[derive(Serialize, TS)]
struct Written {
    /// Existing files that would be replaced. Nothing is written while non-empty.
    clashes: Vec<String>,
}

async fn write(ctx: Ctx, params: WriteExport) -> Result<Written, ApiError> {
    let with_secrets = params.selection.secrets == Some(true);
    let built = build(&ctx, params.selection).await?;
    refuse_blocked(&ctx, &built)?;
    let has_secrets = with_secrets && !built.selected.gathered.secrets.is_empty();
    let workspace = ctx.space()?.root.clone();
    let (path, as_zip) = (params.path, params.as_zip == Some(true));
    let overwrite = params.overwrite == Some(true);
    ctx.blocking(move |_| {
        if has_secrets && save::is_inside(&path, &workspace) {
            return Err(ApiError::refused(
                "this file holds secret values, so it cannot be saved in the workspace folder, \
                 where Git would see it. Choose another location",
            ));
        }
        let files = built.output.files;
        if files.is_empty() {
            return Err(ApiError::refused("there is nothing to export"));
        }
        let single = files.len() == 1 && !built.is_archive;
        let targets = if built.is_archive || as_zip {
            vec![(path, archive(&files).map_err(ApiError::refused)?)]
        } else if single {
            files
                .into_iter()
                .map(|file| (path.clone(), file.bytes))
                .collect()
        } else {
            files
                .into_iter()
                .map(|file| (path.join(file.path), file.bytes))
                .collect()
        };
        let clashes = save::save(&targets, overwrite, has_secrets)?;
        Ok(Written { clashes })
    })
    .await
}

async fn text(ctx: Ctx, params: Selection) -> Result<String, ApiError> {
    let built = build(&ctx, params).await?;
    refuse_blocked(&ctx, &built)?;
    match <[_; 1]>::try_from(built.output.files) {
        Ok([file]) if !built.is_archive => String::from_utf8(file.bytes)
            .map_err(|_| ApiError::internal("the exported file is not text")),
        _ => Err(ApiError::refused("only a text file result can be copied")),
    }
}
