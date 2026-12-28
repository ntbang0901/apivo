//! Các file `.js` nằm cạnh `mock.yaml`: mỗi kịch bản một file, file dùng chung trong `lib/`.

use std::{
    collections::HashSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::{StoreError, disk, load::Stamp};
use crate::{Doc, MockAnswers, MockDoc, MockHelper, MockScenario};

pub(super) const LIB: &str = "lib";
const EXTENSION: &str = "js";

/// Tên file của kịch bản đi được trong header và không trỏ ra ngoài thư mục.
pub fn is_mock_scenario(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte))
}

/// Tên một file `lib/<tên>.js` mà app cho xem và sửa.
pub fn is_mock_helper(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

/// Các file và thư mục thật trong `dir`. Symlink bị bỏ qua: thư mục mock có thể đến từ git, nên không
/// đường nào được dẫn app đọc hay ghi ra ngoài workspace.
fn entries(dir: &Path) -> impl Iterator<Item = (fs::DirEntry, fs::FileType)> {
    let is_real = fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir());
    let found = is_real.then(|| fs::read_dir(dir).ok()).flatten();
    let found = found.into_iter().flatten().filter_map(Result::ok);
    found.filter_map(|entry| {
        let kind = entry.file_type().ok()?;
        Some((entry, kind))
    })
}

/// Các file `.js` thường trong `dir` có tên hợp lệ, theo tên.
fn scripts(dir: &Path, is_named_well: fn(&str) -> bool) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = entries(dir)
        .filter(|(_, kind)| kind.is_file())
        .filter_map(|(entry, _)| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?.to_owned();
            let is_script = path.extension().is_some_and(|end| end == EXTENSION);
            (is_script && is_named_well(&name)).then_some((name, path))
        })
        .collect();
    found.sort();
    found
}

fn all_scripts(home: &Path) -> impl Iterator<Item = PathBuf> {
    let lib = scripts(&home.join(LIB), is_mock_helper);
    let own = scripts(home, is_mock_scenario).into_iter();
    own.chain(lib).map(|(_, path)| path)
}

/// Một file cùng độ dài và giờ sửa của nó, đủ để biết nó đã đổi.
pub type SeenFile = (PathBuf, u64, SystemTime);

fn walk(dir: &Path, found: &mut Vec<SeenFile>) {
    for (entry, kind) in entries(dir) {
        let path = entry.path();
        let name = entry.file_name();
        if name == "node_modules" || name.to_string_lossy().starts_with('.') {
            continue;
        }
        if kind.is_dir() {
            walk(&path, found);
            continue;
        }
        let extension = path.extension().and_then(|end| end.to_str());
        if kind.is_file()
            && extension.is_some_and(|end| ["js", "json", "csv"].contains(&end))
            && let Ok(meta) = entry.metadata()
        {
            let changed = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            found.push((path, meta.len(), changed));
        }
    }
}

/// File mà code của mock đọc được bằng `require` nhưng không nằm trong tài liệu: dữ liệu, file dùng chung
/// giữa các mock, và file `.js` có tên hay chỗ nằm khác thường.
pub fn mock_files_at_run(home: &Path) -> Vec<SeenFile> {
    let mut found = vec![];
    walk(home, &mut found);
    walk(&home.with_file_name("_lib"), &mut found);
    let known: HashSet<PathBuf> = all_scripts(home).collect();
    found.retain(|(path, ..)| !known.contains(path));
    found.sort();
    found
}

/// Các file trong `mocks/_lib`, mọi mock cạnh `home` dùng chung.
pub fn shared_mock_files(home: &Path) -> Vec<PathBuf> {
    let found = mock_files_at_run(home).into_iter().map(|(path, ..)| path);
    found.filter(|path| !path.starts_with(home)).collect()
}

/// Chép sang thư mục của một bản sao những file code đọc lúc chạy mà tài liệu không mang theo, như
/// `data/`. Thiếu chúng thì `require` ở bản sao hỏng.
pub fn carry_mock_files(from: &Path, to: &Path) -> io::Result<()> {
    for (path, ..) in mock_files_at_run(from) {
        let Ok(inside) = path.strip_prefix(from) else {
            continue;
        };
        let target = to.join(inside);
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::copy(&path, &target)?;
    }
    Ok(())
}

/// Mọi file `.js`, `.json`, `.csv` thật dưới `home`.
pub(super) fn every_file(home: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    walk(home, &mut found);
    found.into_iter().map(|(path, ..)| path).collect()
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
    for (path, len, changed) in mock_files_at_run(home) {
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
    for (path, len, changed) in mock_files_at_run(home) {
        bytes.extend_from_slice(format!("\0{}\0{len}\0{changed:?}", path.display()).as_bytes());
    }
    bytes
}

/// Gắn code đọc từ thư mục vào mock trả lời bằng code. File `.js` chưa khai thành một kịch bản.
/// File không phải chữ UTF-8 và symlink để `null`, nhờ vậy không bao giờ bị ghi đè.
pub(super) fn fill(doc: &mut MockDoc, home: &Path) {
    if doc.answers != MockAnswers::Code {
        return;
    }
    let read = |path: &Path| {
        let is_real = fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
        is_real.then(|| fs::read_to_string(path).ok()).flatten()
    };
    for scenario in &mut doc.scenarios {
        scenario.code = is_mock_scenario(&scenario.name)
            .then(|| read(&home.join(&scenario.name).with_extension(EXTENSION)))
            .flatten();
    }
    for (name, path) in scripts(home, is_mock_scenario) {
        if !doc.scenarios.iter().any(|one| one.name == name) {
            doc.scenarios.push(MockScenario {
                code: read(&path),
                name,
                ..MockScenario::default()
            });
        }
    }
    let helpers = scripts(&home.join(LIB), is_mock_helper)
        .into_iter()
        .filter_map(|(name, path)| {
            Some(MockHelper {
                name,
                code: read(&path)?,
            })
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
            if !is_mock_scenario(&scenario.name) {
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
        if !is_mock_helper(&helper.name) {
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
    let lib = home.join(LIB);
    if fs::symlink_metadata(&lib).is_ok_and(|meta| meta.is_symlink())
        && files.iter().any(|(file, _)| file.starts_with(LIB))
    {
        let message = format!("{} là symlink nên app không ghi vào đó", lib.display());
        return Err(StoreError::Refused(message));
    }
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
