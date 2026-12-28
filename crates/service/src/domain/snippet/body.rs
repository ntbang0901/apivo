use std::path::Path;

use s1post_core::{Body, Part};
use s1post_exchange::snippet::{PartContent, SnippetBody, SnippetPart};
use s1post_model::{BodyDef, BodyMode, FileSource, FormContent, FormPart, Param, RequestDef};
use s1post_runner::content_type;

/// A placeholder for the reader, when a file field of the request is empty.
const NOT_CHOSEN: &str = "/path/to/file";

/// The body's original form from `def`, since `sent` is the engine's assembled bytes.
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

/// Names of files whose content is in the form, so not yet on disk.
pub(super) fn embedded(def: &RequestDef) -> Vec<String> {
    let parts = def.body.iter().flat_map(|body| &body.formdata);
    parts
        .filter(|part| !part.disabled && matches!(part.content, FormContent::Inline(_)))
        .map(embedded_name)
        .collect()
}

/// Names of fields with no file chosen; empty when the body itself is an unchosen file. `None`
/// means nothing is missing.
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

/// For a field with no file the engine sends an empty one and notes it, while the code writes a
/// placeholder path. Give the engine a file so that note does not leak into the code's notes.
pub(super) fn stand_in_files(body: &mut BodyDef) {
    // Not left empty, since the engine treats an empty body as none.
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

/// A path starting with a variable has no known type yet.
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
    // A text body holds no file, so reading cannot fail.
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

/// One form field becomes one or more parts. `kinds` are the types of the remaining files.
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

/// The content type the engine gives each file, in body order.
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
