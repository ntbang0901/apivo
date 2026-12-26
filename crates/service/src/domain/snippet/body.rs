use std::path::Path;

use s1post_core::{Body, Part};
use s1post_exchange::snippet::{PartContent, SnippetBody, SnippetPart};
use s1post_model::{BodyDef, BodyMode, FileSource, FormContent, FormPart, Param, RequestDef};
use s1post_runner::content_type;

/// Chỗ để người đọc tự điền, khi ô file trong request còn trống.
const NOT_CHOSEN: &str = "/path/to/file";

/// Lấy dạng gốc của body từ `def`, vì `sent` là body engine đã ghép thành byte.
pub(super) fn of(def: &RequestDef, sent: &Body) -> SnippetBody {
    let Some(def) = def.body.as_ref().filter(|body| !body.disabled) else {
        return SnippetBody::None;
    };
    match &def.mode {
        Some(BodyMode::UrlEncoded) => SnippetBody::Form(fields(&def.urlencoded)),
        Some(BodyMode::FormData) => SnippetBody::Multipart(parts(&def.formdata, sent)),
        Some(BodyMode::File) => match &def.file {
            Some(FileSource::Content(_)) => text(sent),
            Some(FileSource::Path(path)) if !path.is_empty() => SnippetBody::File(path.clone()),
            Some(FileSource::Path(_)) | None => SnippetBody::File(NOT_CHOSEN.to_owned()),
        },
        Some(BodyMode::Raw | BodyMode::GraphQl) => text(sent),
        Some(BodyMode::Other(_)) | None => SnippetBody::None,
    }
}

/// Tên các file mà nội dung nằm ngay trong form, nên trên máy chưa có.
pub(super) fn embedded(def: &RequestDef) -> Vec<String> {
    let parts = def.body.iter().flat_map(|body| &body.formdata);
    parts
        .filter(|part| !part.disabled && matches!(part.content, FormContent::Inline(_)))
        .map(embedded_name)
        .collect()
}

/// Tên các ô chưa chọn file, trống khi chính body là file chưa chọn. `None` là không thiếu file nào.
pub(super) fn unchosen(def: &RequestDef) -> Option<Vec<String>> {
    let body = def.body.as_ref().filter(|body| !body.disabled)?;
    if body.mode == Some(BodyMode::File) {
        return lacks_file(body.file.as_ref()).then(Vec::new);
    }
    let parts = body.formdata.iter();
    let lacking = parts.filter(|part| !part.disabled && lacks_files(&part.content));
    let names: Vec<_> = lacking.map(|part| part.key.clone()).collect();
    (body.mode == Some(BodyMode::FormData) && !names.is_empty()).then_some(names)
}

/// Ô chưa chọn file thì engine gửi file trống và nhắc như vậy, còn code lại ghi đường dẫn tạm. Đưa
/// sẵn một file cho engine để lời nhắc đó không lẫn vào ghi chú của code.
pub(super) fn stand_in_files(body: &mut BodyDef) {
    // Không để trống, vì engine coi body trống như không có body.
    let content = "AA==".to_owned();
    if lacks_file(body.file.as_ref()) {
        body.file = Some(FileSource::Content(content.clone()));
    }
    for part in &mut body.formdata {
        if lacks_files(&part.content) {
            part.content = FormContent::Inline(content.clone());
        }
    }
}

fn lacks_file(source: Option<&FileSource>) -> bool {
    source.is_none_or(|source| matches!(source, FileSource::Path(path) if path.is_empty()))
}

fn lacks_files(content: &FormContent) -> bool {
    matches!(content, FormContent::Files(paths) if paths.iter().all(String::is_empty))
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
    let enabled = parts.iter().filter(|part| !part.disabled);
    enabled
        .flat_map(|part| contents(part, &mut kinds))
        .collect()
}

/// Một ô của form thành một hay nhiều phần. `kinds` là kiểu của các file còn lại.
fn contents(part: &FormPart, kinds: &mut impl Iterator<Item = String>) -> Vec<SnippetPart> {
    let own = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let (own_kind, own_name) = (own(&part.content_type), own(&part.file_name));
    let new = |content, content_type| SnippetPart {
        name: part.key.clone(),
        content,
        content_type,
    };
    let file = |path: &str, name: String, kind| {
        let content = PartContent::File {
            path: path.to_owned(),
            name,
            guessed: own_kind.is_none(),
        };
        new(content, kind)
    };
    match &part.content {
        FormContent::Text(text) => vec![new(PartContent::Text(text.clone()), own_kind)],
        FormContent::Inline(_) => {
            let name = embedded_name(part);
            let guess = || content_type(Path::new(&name));
            let kind = own_kind.clone().unwrap_or_else(guess);
            vec![file(&name, name.clone(), Some(kind))]
        }
        FormContent::Files(paths) => {
            let name = |path: &str| own_name.clone().unwrap_or_else(|| base_name(path).into());
            let chosen: Vec<_> = paths.iter().filter(|path| !path.is_empty()).collect();
            if chosen.is_empty() {
                return vec![file(NOT_CHOSEN, name(NOT_CHOSEN), own_kind.clone())];
            }
            let one = |path: &String| {
                let kind = kinds.next().or_else(|| own_kind.clone());
                file(path, name(path), kind)
            };
            chosen.into_iter().map(one).collect()
        }
    }
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn embedded_name(part: &FormPart) -> String {
    let own = part.file_name.as_deref().unwrap_or_default();
    let known = [own, &part.key].map(base_name);
    let name = known.into_iter().find(|name| !name.is_empty());
    name.unwrap_or("file").to_owned()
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
