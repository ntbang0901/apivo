use std::path::Path;

use s1post_core::{Body, Part};
use s1post_exchange::snippet::{PartContent, SnippetBody, SnippetPart};
use s1post_model::{BodyMode, FileSource, FormContent, FormPart, Param, RequestDef};

/// Lấy dạng gốc của body từ `def`, vì `sent` là body engine đã ghép thành byte.
pub(super) fn of(def: &RequestDef, sent: &Body) -> SnippetBody {
    let Some(def) = def.body.as_ref().filter(|body| !body.disabled) else {
        return SnippetBody::None;
    };
    match &def.mode {
        Some(BodyMode::UrlEncoded) => SnippetBody::Form(fields(&def.urlencoded)),
        Some(BodyMode::FormData) => SnippetBody::Multipart(parts(&def.formdata, sent)),
        Some(BodyMode::File) => match &def.file {
            Some(FileSource::Path(path)) => SnippetBody::File(path.clone()),
            Some(FileSource::Content(_)) | None => text(sent),
        },
        Some(BodyMode::Raw | BodyMode::GraphQl) => text(sent),
        Some(BodyMode::Other(_)) | None => SnippetBody::None,
    }
}

/// Đường dẫn mở đầu bằng biến thì chưa biết là loại nào.
pub(super) fn has_relative_file(body: &SnippetBody) -> bool {
    let is_relative = |path: &str| Path::new(path).is_relative() && !path.starts_with("{{");
    match body {
        SnippetBody::File(path) => is_relative(path),
        SnippetBody::Multipart(parts) => parts.iter().any(|part| match &part.content {
            PartContent::File { path, .. } => is_relative(path),
            PartContent::Text(_) => false,
        }),
        _ => false,
    }
}

fn text(body: &Body) -> SnippetBody {
    // Body dạng chữ không có file bên trong nên đọc không thể lỗi.
    let bytes = body.read_all().unwrap_or_default();
    SnippetBody::Text(String::from_utf8_lossy(&bytes).into_owned())
}

fn fields(params: &[Param]) -> Vec<(String, String)> {
    let enabled = params.iter().filter(|param| !param.disabled);
    enabled
        .map(|param| (param.key.clone(), param.value.clone().unwrap_or_default()))
        .collect()
}

fn parts(parts: &[FormPart], sent: &Body) -> Vec<SnippetPart> {
    let mut kinds = file_kinds(sent).into_iter();
    let mut out = vec![];
    for part in parts.iter().filter(|part| !part.disabled) {
        let own_kind = part.content_type.clone().filter(|kind| !kind.is_empty());
        match &part.content {
            FormContent::Text(text) => out.push(SnippetPart {
                name: part.key.clone(),
                content: PartContent::Text(text.clone()),
                content_type: own_kind,
            }),
            FormContent::Files(paths) => out.extend(paths.iter().map(|path| {
                let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
                let name = part.file_name.clone().filter(|name| !name.is_empty());
                SnippetPart {
                    name: part.key.clone(),
                    content: PartContent::File {
                        path: path.clone(),
                        name: name.unwrap_or_else(|| base.to_owned()),
                        guessed: own_kind.is_none(),
                    },
                    content_type: kinds.next().or_else(|| own_kind.clone()),
                }
            })),
        }
    }
    out
}

/// Kiểu nội dung engine gắn cho từng file, theo thứ tự trong body.
fn file_kinds(body: &Body) -> Vec<String> {
    let mut kinds = vec![];
    let mut head = String::new();
    for part in body.parts() {
        match part {
            Part::Bytes(bytes) => head += &String::from_utf8_lossy(bytes),
            Part::File { .. } => {
                let line = head
                    .lines()
                    .rfind(|line| line.starts_with("Content-Type: "));
                let kind = line.and_then(|line| line.strip_prefix("Content-Type: "));
                kinds.push(kind.unwrap_or_default().to_owned());
                head.clear();
            }
        }
    }
    kinds
}
