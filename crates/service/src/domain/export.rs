//! Đưa dữ liệu của workspace ra file: `plan` cho xem sẽ có gì trong file, `write` ghi ra đĩa, `text`
//! trả nội dung để sao chép. Không việc nào sửa workspace.

mod gather;
mod plain;
mod save;

use std::path::PathBuf;

use s1post_exchange::{
    Chosen, OptionSpec,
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
use gather::{Gathered, gather};
use plain::PlainSecret;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("export.formats", formats),
        Route::new("export.plan", plan),
        Route::new("export.write", write),
        Route::new("export.text", text),
    ]
}

/// Một định dạng ghi ra được, và những gì người dùng chọn được khi ghi.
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
    /// ID của collection, folder, request và môi trường (`globals` là biến toàn cục). Bỏ trống là cả
    /// workspace.
    items: Option<Vec<String>>,
    format: String,
    #[ts(optional, type = "Record<string, JsonValue>")]
    options: Option<Map<String, Value>>,
    /// Ghi cả giá trị của biến bí mật.
    secrets: Option<bool>,
    /// Ghi giá trị riêng của máy này thay cho giá trị chung.
    local_values: Option<bool>,
}

#[derive(Serialize, TS)]
struct ExportFile {
    name: String,
    size: u32,
}

/// Một thứ không đi theo file, hoặc đi theo cách khác.
#[derive(Serialize, TS)]
struct ExportNote {
    item: String,
    /// Đường đi tới phần tử, ví dụ `Cửa hàng / Đơn / Tạo đơn`.
    name: String,
    note: OmissionNote,
}

/// Các biến bí mật của một collection, một môi trường hay của biến toàn cục.
#[derive(Serialize, TS)]
struct SecretsOf {
    item: String,
    name: String,
    variables: Vec<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ExportPlan {
    files: Vec<ExportFile>,
    /// Tên gợi ý cho file sẽ lưu: chính file đó, hoặc file ZIP chứa mọi file.
    file_name: String,
    zip_name: String,
    /// Luôn là một file ZIP, không ghi ra thư mục được.
    archive: bool,
    /// Chỉ có một file chữ, nên sao chép được.
    is_text: bool,
    /// Các biến bí mật có giá trị trên máy này, theo nơi chứa chúng.
    secrets: Vec<SecretsOf>,
    /// Số biến có giá trị riêng khác giá trị chung.
    local_values: u32,
    /// Mật khẩu và token viết thẳng, sẽ nằm trong file.
    plain: Vec<PlainSecret>,
    /// Workspace đang chặn: còn chỗ viết thẳng thì chưa xuất.
    blocked: bool,
    omissions: Vec<ExportNote>,
    /// Tên những phần tử còn chữ chưa lưu. File xuất lấy bản đã lưu.
    unsaved: Vec<String>,
}

struct Built {
    gathered: Gathered,
    output: Output,
    is_archive: bool,
}

async fn build(ctx: &Ctx, selection: Selection) -> Result<Built, ApiError> {
    let writer = *writers()
        .iter()
        .find(|writer| writer.id() == selection.format)
        .ok_or_else(|| ApiError::invalid("không có định dạng này"))?;
    let options = selection.options.clone().unwrap_or_default();
    let gathered = gather(ctx, selection, writer).await?;
    ctx.blocking(move |_| {
        let chosen = Chosen::new(writer.options(), &options);
        let output = writer
            .write(&gathered.export, &chosen)
            .map_err(ApiError::refused)?;
        Ok(Built {
            gathered,
            output,
            is_archive: writer.is_archive(),
        })
    })
    .await
}

/// Chỉ những chỗ bộ quét cũng nhận ra mới chặn, vì chỗ khác không cất hay bỏ qua được.
fn is_blocked(ctx: &Ctx, gathered: &Gathered) -> Result<bool, ApiError> {
    Ok(gathered.plain.iter().any(PlainSecret::is_scanned) && scan::blocks(ctx)?)
}

fn refuse_blocked(ctx: &Ctx, built: &Built) -> Result<(), ApiError> {
    if is_blocked(ctx, &built.gathered)? {
        return Err(ApiError::refused(
            "còn bí mật viết thẳng mà workspace này đang chặn. Hãy cất vào biến bí mật hoặc nói đó \
             không phải bí mật rồi xuất lại",
        ));
    }
    Ok(())
}

async fn plan(ctx: Ctx, params: Selection) -> Result<ExportPlan, ApiError> {
    let Built {
        gathered,
        output,
        is_archive,
    } = build(&ctx, params).await?;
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
        .unreadable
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
        blocked: is_blocked(&ctx, &gathered)?,
        is_text: single.is_some(),
        file_name: single.unwrap_or_else(|| zip_name.clone()),
        zip_name,
        files,
        archive: is_archive,
        secrets: gathered.secrets,
        local_values: gathered.local_values,
        plain: gathered.plain,
        omissions,
        unsaved: gathered.unsaved,
    })
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct WriteExport {
    #[serde(flatten)]
    #[ts(flatten)]
    selection: Selection,
    /// File sẽ ghi. Có nhiều file mà không nén thì đây là thư mục chứa chúng.
    path: PathBuf,
    as_zip: Option<bool>,
    /// Người dùng đã đồng ý thay những file đang có.
    overwrite: Option<bool>,
}

#[derive(Serialize, TS)]
struct Written {
    /// Những file đang có sẽ bị thay. Khác rỗng thì chưa ghi gì.
    clashes: Vec<String>,
}

async fn write(ctx: Ctx, params: WriteExport) -> Result<Written, ApiError> {
    let with_secrets = params.selection.secrets == Some(true);
    let built = build(&ctx, params.selection).await?;
    refuse_blocked(&ctx, &built)?;
    let has_secrets = with_secrets && !built.gathered.secrets.is_empty();
    let workspace = ctx.space()?.root.clone();
    let (path, as_zip) = (params.path, params.as_zip == Some(true));
    let overwrite = params.overwrite == Some(true);
    ctx.blocking(move |_| {
        if has_secrets && save::is_inside(&path, &workspace) {
            return Err(ApiError::refused(
                "file này có giá trị bí mật nên không lưu vào thư mục workspace, vì Git sẽ thấy nó. \
                 Hãy chọn chỗ khác",
            ));
        }
        let files = built.output.files;
        if files.is_empty() {
            return Err(ApiError::refused("không có gì để xuất"));
        }
        let single = files.len() == 1 && !built.is_archive;
        let targets = if built.is_archive || as_zip {
            vec![(path, archive(&files).map_err(ApiError::refused)?)]
        } else if single {
            files.into_iter().map(|file| (path.clone(), file.bytes)).collect()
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
            .map_err(|_| ApiError::internal("file xuất không phải là chữ")),
        _ => Err(ApiError::refused(
            "chỉ sao chép được khi kết quả là một file chữ",
        )),
    }
}
