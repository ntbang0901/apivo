//! Chỉ phần tử bằng đường dẫn file, đường dẫn tên như "Cửa hàng/Đơn/Xem", hoặc ID.

use std::path::Path;

use anyhow::Result;
use icu_normalizer::ComposingNormalizerBorrowed;
use s1post_shared::workspace::real;
use s1post_store::{Entry, GLOBALS, Kind, Workspace};
use serde_json::{Value, json};

use crate::fail::{Code, Fail};

/// Số mục trùng tên được kể trong câu lỗi. `--json` luôn có đủ.
const LISTED: usize = 10;

/// Chữ để so tên: bộ gõ tiếng Việt có hai cách ghép dấu cho cùng một chữ.
pub fn normal(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(text.trim())
        .into_owned()
}

pub fn folded(text: &str) -> String {
    normal(text).to_lowercase()
}

/// Tên các cấp từ collection tới phần tử.
pub fn trail(files: &Workspace, id: &str) -> Vec<String> {
    let line = files.lineage(id);
    line.iter()
        .rev()
        .map(|entry| entry.doc.name().to_owned())
        .collect()
}

/// Đường dẫn tên của phần tử, gõ lại được ở mọi lệnh.
pub fn address(files: &Workspace, id: &str) -> String {
    trail(files, id).join("/")
}

/// Đường dẫn file tính từ gốc workspace, luôn dùng dấu `/`.
pub fn relative(files: &Workspace, path: &Path) -> String {
    relative_of(path.strip_prefix(files.root()).unwrap_or(path))
}

pub fn relative_of(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

/// Phần tử thuộc một trong các loại đã cho. `what` là tên loại để nói trong câu lỗi.
pub fn item<'a>(files: &'a Workspace, key: &str, kinds: &[Kind], what: &str) -> Result<&'a Entry> {
    let mut found = lookup(files, key, kinds);
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(missing(files, key, kinds, what).into()),
        _ => Err(ambiguous(files, key, what, &found).into()),
    }
}

/// Mọi phần tử khớp với chữ đã gõ. Đường dẫn file và ID thắng tên.
pub fn lookup<'a>(files: &'a Workspace, key: &str, kinds: &[Kind]) -> Vec<&'a Entry> {
    let fits = |entry: &&Entry| kinds.contains(&entry.kind) && entry.id != GLOBALS;
    if let Some(entry) = by_path(files, key).filter(fits) {
        return vec![entry];
    }
    if let Some(entry) = files.get(key).ok().filter(fits) {
        return vec![entry];
    }
    let wanted = normal(key);
    let wanted = wanted.trim_matches('/');
    let ends = format!("/{wanted}");
    let mut full = vec![];
    let mut tail = vec![];
    for entry in files.entries().filter(fits) {
        let name = normal(&address(files, &entry.id));
        if name == wanted {
            full.push(entry);
        } else if name.ends_with(&ends) {
            tail.push(entry);
        }
    }
    let mut found = if full.is_empty() { tail } else { full };
    found.sort_by(|one, two| one.path.cmp(&two.path));
    found
}

/// File của phần tử, hoặc thư mục của collection và folder.
fn by_path<'a>(files: &'a Workspace, key: &str) -> Option<&'a Entry> {
    let typed = Path::new(key);
    let place = [typed.to_owned(), files.root().join(typed)]
        .into_iter()
        .find(|path| path.exists())?;
    let place = real(&place);
    files.entries().find(|entry| {
        let path = real(&entry.path);
        path == place || (entry.kind.has_directory() && path.parent() == Some(place.as_path()))
    })
}

pub fn view(files: &Workspace, entry: &Entry) -> Value {
    json!({
        "id": entry.id,
        "kind": entry.kind,
        "name": entry.doc.name(),
        "path": address(files, &entry.id),
        "file": relative(files, &entry.path),
    })
}

fn ambiguous(files: &Workspace, key: &str, what: &str, found: &[&Entry]) -> Fail {
    let mut lines: Vec<_> = found
        .iter()
        .take(LISTED)
        .map(|entry| {
            let file = relative(files, &entry.path);
            format!("  {}  ({file}, ID {})", address(files, &entry.id), entry.id)
        })
        .collect();
    if found.len() > LISTED {
        lines.push(format!("  … và {} mục nữa", found.len() - LISTED));
    }
    let mut fail = Fail::new(
        Code::Ambiguous,
        format!(
            "có {} {what} khớp với \"{key}\", hãy ghi rõ bằng đường dẫn file hoặc ID:\n{}",
            found.len(),
            lines.join("\n")
        ),
    );
    fail.matches = found.iter().map(|entry| view(files, entry)).collect();
    fail
}

fn missing(files: &Workspace, key: &str, kinds: &[Kind], what: &str) -> Fail {
    let wanted = folded(key.rsplit('/').next().unwrap_or(key));
    let mut near: Vec<String> = files
        .entries()
        .filter(|entry| kinds.contains(&entry.kind) && entry.id != GLOBALS)
        .filter(|entry| {
            let name = folded(entry.doc.name());
            !wanted.is_empty() && (name.contains(&wanted) || wanted.contains(&name))
        })
        .map(|entry| address(files, &entry.id))
        .collect();
    near.sort();
    near.truncate(5);
    let mut message = format!("không có {what} nào khớp với \"{key}\"");
    if !near.is_empty() {
        message += &format!(", có phải là: {}?", near.join(", "));
    }
    Fail::not_found(message)
}
