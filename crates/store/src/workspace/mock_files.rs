//! Các file `.js` nằm cạnh `mock.yaml`: mỗi kịch bản một file, file dùng chung trong `lib/`.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::{StoreError, disk, load::Stamp};
use crate::{Doc, MockAnswers, MockDoc, MockHelper, MockScenario};

pub(super) const LIB: &str = "lib";
const EXTENSION: &str = "js";

/// Tên file của kịch bản đi được trong header và không trỏ ra ngoài thư mục.
fn is_scenario(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte))
}

fn is_helper(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

/// Các file `.js` thường trong `dir`, theo tên. Symlink bị bỏ qua.
fn scripts(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut found: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?.to_owned();
            let is_script = path.extension().is_some_and(|end| end == EXTENSION);
            (is_script && !name.starts_with('.')).then_some((name, path))
        })
        .collect();
    found.sort();
    found
}

fn all_scripts(home: &Path) -> impl Iterator<Item = PathBuf> {
    let lib = scripts(&home.join(LIB));
    scripts(home).into_iter().chain(lib).map(|(_, path)| path)
}

/// File code đọc lúc chạy mà không nằm trong tài liệu: dữ liệu trong `data/` và file dùng chung giữa các
/// mock. Chỉ tính độ dài và giờ sửa, để mock đang chạy biết mà đọc lại.
fn read_at_run(home: &Path) -> impl Iterator<Item = (PathBuf, u64, SystemTime)> {
    let shared = home.with_file_name("_lib");
    let mut found: Vec<_> = [home.join("data"), shared]
        .iter()
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            meta.is_file()
                .then(|| (entry.path(), meta.len(), meta.modified().ok()))
        })
        .map(|(path, len, changed)| (path, len, changed.unwrap_or(SystemTime::UNIX_EPOCH)))
        .collect();
    found.sort();
    found.into_iter()
}

/// Dấu nhận thay đổi của cả thư mục mock, để lần đọc sau không bỏ sót file `.js` vừa sửa.
pub(super) fn stamp(yaml: &Path) -> Stamp {
    let meta = fs::metadata(yaml).ok()?;
    let mut latest = meta.modified().ok()?;
    let mut hasher = DefaultHasher::new();
    meta.len().hash(&mut hasher);
    let home = yaml.parent()?;
    for path in all_scripts(home) {
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        path.hash(&mut hasher);
        meta.len().hash(&mut hasher);
        let changed = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        changed.hash(&mut hasher);
        latest = latest.max(changed);
    }
    for (path, len, changed) in read_at_run(home) {
        (path, len, changed).hash(&mut hasher);
        latest = latest.max(changed);
    }
    Some((latest, hasher.finish()))
}

/// Nội dung dùng để nhận ra mock đã đổi: `mock.yaml` rồi tới từng file `.js`.
pub(super) fn combined(yaml: &Path, mut bytes: Vec<u8>) -> Vec<u8> {
    let Some(home) = yaml.parent() else {
        return bytes;
    };
    for path in all_scripts(home) {
        let name = path.strip_prefix(home).unwrap_or(&path);
        let content = fs::read(&path).unwrap_or_default();
        bytes.push(0);
        bytes.extend_from_slice(name.to_string_lossy().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&content.len().to_le_bytes());
        bytes.extend_from_slice(&content);
    }
    for (path, len, changed) in read_at_run(home) {
        bytes.extend_from_slice(format!("\0{}\0{len}\0{changed:?}", path.display()).as_bytes());
    }
    bytes
}

/// Gắn code đọc từ thư mục vào mock trả lời bằng code. File `.js` chưa khai thành một kịch bản.
/// File không phải chữ UTF-8 để `null`, nhờ vậy không bao giờ bị ghi đè.
pub(super) fn fill(doc: &mut MockDoc, home: &Path) {
    if doc.answers != MockAnswers::Code {
        return;
    }
    let read = |path: &Path| fs::read_to_string(path).ok();
    for scenario in &mut doc.scenarios {
        scenario.code = is_scenario(&scenario.name)
            .then(|| read(&home.join(&scenario.name).with_extension(EXTENSION)))
            .flatten();
    }
    for (name, path) in scripts(home) {
        if is_scenario(&name) && !doc.scenarios.iter().any(|one| one.name == name) {
            doc.scenarios.push(MockScenario {
                code: read(&path),
                name,
                ..MockScenario::default()
            });
        }
    }
    let helpers = scripts(&home.join(LIB))
        .into_iter()
        .filter_map(|(name, path)| {
            let code = read(&path)?;
            is_helper(&name).then_some(MockHelper { name, code })
        });
    doc.helpers = Some(helpers.collect());
}

/// Các file `.js` của một mock, đường dẫn tính từ thư mục của nó.
pub(super) fn texts(doc: &Doc) -> Result<Vec<(PathBuf, &str)>, StoreError> {
    let Doc::Mock(doc) = doc else {
        return Ok(vec![]);
    };
    let mut files = vec![];
    for scenario in &doc.scenarios {
        if let Some(code) = &scenario.code {
            if !is_scenario(&scenario.name) {
                return Err(StoreError::Refused(format!(
                    "tên kịch bản \"{}\" chỉ được gồm chữ thường, số, - và _",
                    scenario.name
                )));
            }
            let file = Path::new(&scenario.name).with_extension(EXTENSION);
            files.push((file, code.as_str()));
        }
    }
    for helper in doc.helpers.iter().flatten() {
        if !is_helper(&helper.name) {
            return Err(StoreError::Refused(format!(
                "tên file dùng chung \"{}\" chỉ được gồm chữ không dấu, số, - và _",
                helper.name
            )));
        }
        let file = Path::new(LIB).join(&helper.name).with_extension(EXTENSION);
        files.push((file, helper.code.as_str()));
    }
    Ok(files)
}

/// Những file `.js` cần ghi để thư mục khớp với `doc`: chỉ file khác với bản đang có.
pub(super) fn changed<'a>(
    home: &Path,
    doc: &'a Doc,
) -> Result<Vec<(PathBuf, &'a str)>, StoreError> {
    let mut files = texts(doc)?;
    files.retain(|(file, code)| {
        fs::read(home.join(file)).map_or(true, |old| old != code.as_bytes())
    });
    Ok(files
        .into_iter()
        .map(|(file, code)| (home.join(file), code))
        .collect())
}

/// File của kịch bản và của `lib` đã bị bỏ khỏi mock. Chỉ file từng có trong `old` mới bị xóa.
pub(super) fn dropped(home: &Path, old: &Doc, new: &Doc) -> Vec<PathBuf> {
    let (Doc::Mock(old), Doc::Mock(new)) = (old, new) else {
        return vec![];
    };
    let mut gone = vec![];
    for scenario in old.scenarios.iter().filter(|one| one.code.is_some()) {
        if !new.scenarios.iter().any(|one| one.name == scenario.name) {
            gone.push(home.join(&scenario.name).with_extension(EXTENSION));
        }
    }
    if let (Some(old), Some(new)) = (&old.helpers, &new.helpers) {
        for helper in old {
            if !new.iter().any(|one| one.name == helper.name) {
                gone.push(home.join(LIB).join(&helper.name).with_extension(EXTENSION));
            }
        }
    }
    gone
}

/// Ghi các file `.js` đã đổi. Gọi trước khi ghi `mock.yaml`, để dừng giữa chừng không mất code.
pub(super) fn write(home: &Path, doc: &Doc) -> Result<(), StoreError> {
    for (path, code) in changed(home, doc)? {
        disk::write(&path, code)?;
    }
    Ok(())
}

pub(super) fn remove(paths: &[PathBuf]) {
    for path in paths {
        // Không xóa được thì file hiện lại thành một kịch bản, người dùng thấy và xóa tiếp được.
        let _ = fs::remove_file(path);
    }
}
