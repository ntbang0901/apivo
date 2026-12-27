//! Soát cả thư mục workspace: file hỏng, khóa lạ, ID trùng, tham chiếu tới thứ không còn, tên file
//! không mang sang máy khác được. Đọc thẳng từ đĩa nên dòng lệnh cũng dùng được.

mod references;

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{
    Doc, Kind, Manifest, Parsed, Problem, StoreError, Workspace, id_from, kind_of, new_id,
    parse_file,
    workspace::{is_portable, parse, slug, write_atomically},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FindingCode {
    /// File không đọc được: sai YAML, sai kiểu dữ liệu, không phải UTF-8.
    Broken,
    /// Còn dấu xung đột của Git.
    ConflictMarkers,
    UnknownKey,
    DuplicateId,
    /// Trỏ tới một phần tử, file hay mục trong két không còn.
    MissingReference,
    /// Tên file không đặt được trên hệ điều hành khác.
    BadFileName,
    DuplicateVariable,
    /// Bản chép do iCloud, Dropbox hay công cụ đồng bộ tạo ra khi hai máy cùng sửa.
    SyncCopy,
    /// Biến bí mật có giá trị nằm trong file.
    SecretInFile,
}

/// Cách app tự sửa được.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Fix {
    /// Cấp ID mới cho file đứng sau.
    NewId,
    Rename {
        to: String,
    },
    DropKey {
        key: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Tính từ thư mục workspace, dùng `/`.
    pub path: String,
    #[ts(type = "number | null")]
    pub line: Option<u64>,
    #[ts(type = "number | null")]
    pub column: Option<u64>,
    pub code: FindingCode,
    /// Câu cho người dùng.
    pub message: String,
    pub fix: Option<Fix>,
}

/// Khóa mà app tự ghi vào `s1post.yaml` ngoài những trường của [`Manifest`].
const MANIFEST_KEYS: [&str; 2] = ["environment", "look"];

/// Nơi chứa file dữ liệu của dataset.
const DATA_FILES: &str = "datasets/files/";

struct Item {
    path: String,
    text: String,
    parsed: Parsed,
    kind: Kind,
}

/// Một thư mục hay file nằm trong phần app quản lý.
struct Found {
    path: String,
    is_dir: bool,
}

/// `vault` là tên các mục trong két của máy này; `None` thì không soát tham chiếu vào két.
pub fn lint(root: &Path, vault: Option<&[String]>) -> Vec<Finding> {
    let mut findings = vec![];
    let mut files = vec![];
    for name in ["s1post.yaml", "globals.yaml"] {
        if root.join(name).is_file() {
            files.push(Found {
                path: name.to_owned(),
                is_dir: false,
            });
        }
    }
    for name in Workspace::ITEM_PATHS {
        walk(root, name, &mut files);
    }
    let mut items = vec![];
    for found in files.iter().filter(|found| !found.is_dir) {
        let Ok(bytes) = fs::read(root.join(&found.path)) else {
            continue;
        };
        if found.path == "s1post.yaml" {
            manifest(&found.path, &bytes, &mut findings);
        } else if let Some(kind) = kind_of(&found.path) {
            match read_item(&found.path, kind, &bytes) {
                Ok(item) => items.push(item),
                Err(finding) => findings.push(finding),
            }
        }
    }
    names(&files, &mut findings);
    for item in &items {
        inside_item(item, &mut findings);
    }
    let ids = duplicates(&items, &mut findings);
    references::check(root, &items, &ids, vault, &mut findings);
    findings.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    findings
}

/// Soát riêng một file đang soạn. Tham chiếu và ID cần cả workspace nên không soát ở đây.
pub fn lint_text(path: &str, text: &str) -> Vec<Finding> {
    let mut findings = vec![];
    let bytes = text.as_bytes();
    if path == "s1post.yaml" {
        manifest(path, bytes, &mut findings);
    } else if let Some(kind) = kind_of(path) {
        match read_item(path, kind, bytes) {
            Ok(item) => inside_item(&item, &mut findings),
            Err(finding) => findings.push(finding),
        }
    } else if (path.ends_with(".yaml") || path.ends_with(".yml"))
        && let Err(problem) = parse::<Value>(text)
    {
        findings.push(broken(path, bytes, problem));
    }
    findings
}

fn read_item(path: &str, kind: Kind, bytes: &[u8]) -> Result<Item, Finding> {
    match parse_file(kind, bytes) {
        Ok(parsed) => Ok(Item {
            path: path.to_owned(),
            text: String::from_utf8_lossy(bytes).into_owned(),
            // Chỗ đặt file chỉ cho biết đây là một mục, loại nào thì chính file mới nói.
            kind: parsed.doc.kind(),
            parsed,
        }),
        Err(problem) => Err(broken(path, bytes, problem)),
    }
}

/// Những gì chỉ cần đọc một file là biết.
fn inside_item(item: &Item, findings: &mut Vec<Finding>) {
    let extra = item.parsed.doc.extra();
    unknown_keys(&item.path, &item.text, extra, &[], findings);
    variables(item, findings);
    if let Doc::Dataset(doc) = &item.parsed.doc
        && let Some(clash) = doc.name_clash()
    {
        let message = format!("{clash}. Sửa xong app mới lưu được dataset này");
        findings.push(finding(&item.path, FindingCode::Broken, message));
    }
}

/// Theo đúng thứ tự mà lúc đọc workspace đi qua: file mô tả, các file, rồi tới thư mục con.
fn walk(root: &Path, dir: &str, found: &mut Vec<Found>) {
    let Ok(entries) = fs::read_dir(root.join(dir)) else {
        return;
    };
    let mut inside: Vec<(bool, bool, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let kind = entry.file_type().ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_head = matches!(name.as_str(), "collection.yaml" | "folder.yaml");
            (!name.starts_with('.') && !kind.is_symlink()).then_some((
                kind.is_dir(),
                !is_head,
                name,
            ))
        })
        .collect();
    // Tên không kèm đuôi đứng trước, để "x.yaml" trước "x 2.yaml".
    inside.sort_by_cached_key(|(is_dir, not_head, name)| {
        let stem = name.strip_suffix(".yaml").unwrap_or(name).to_owned();
        (*is_dir, *not_head, stem)
    });
    for (is_dir, _, name) in inside {
        let path = format!("{dir}/{name}");
        found.push(Found {
            path: path.clone(),
            is_dir,
        });
        if is_dir {
            walk(root, &path, found);
        }
    }
}

fn finding(path: &str, code: FindingCode, message: impl Into<String>) -> Finding {
    Finding {
        path: path.to_owned(),
        line: None,
        column: None,
        code,
        message: message.into(),
        fix: None,
    }
}

/// Dòng đầu tiên đúng ý, đếm từ 1.
fn line_of(text: &str, is_it: impl Fn(&str) -> bool) -> Option<u64> {
    u64::try_from(text.lines().position(is_it)? + 1).ok()
}

/// Những cách viết một khóa ở đầu dòng.
fn heads(key: &str) -> [String; 3] {
    [
        format!("{key}:"),
        format!("\"{key}\":"),
        format!("'{key}':"),
    ]
}

/// Dòng của một khóa ở cấp ngoài cùng, đếm từ 1.
fn line_of_key(text: &str, key: &str) -> Option<u64> {
    let heads = heads(key);
    line_of(text, |line| heads.iter().any(|head| line.starts_with(head)))
}

/// Dòng khai báo biến tên `name` lần thứ `nth`, đếm từ 0. Tên biến còn có thể nằm trong giá trị
/// hay mô tả của biến khác nên phải đúng chỗ ghi tên.
fn line_of_variable(text: &str, name: &str, nth: usize) -> Option<u64> {
    let is_name = |line: &str| {
        // Không thụt vào thì là tên của chính môi trường hay collection.
        let line = line.strip_prefix([' ', '-']).unwrap_or_default();
        let line = line.trim_start_matches([' ', '-']);
        let value = line.strip_prefix("name:").map(str::trim);
        value.is_some_and(|value| value.trim_matches(['"', '\'']) == name)
    };
    let mut found = text.lines().enumerate().filter(|(_, line)| is_name(line));
    u64::try_from(found.nth(nth)?.0 + 1).ok()
}

fn broken(path: &str, bytes: &[u8], problem: Problem) -> Finding {
    let text = String::from_utf8_lossy(bytes);
    let marker = text.lines().position(|line| line.starts_with("<<<<<<<"));
    if let Some(at) = marker {
        return Finding {
            line: u64::try_from(at + 1).ok(),
            ..finding(
                path,
                FindingCode::ConflictMarkers,
                "còn dấu <<<<<<< của Git. Giải quyết trong mục Git, hoặc sửa tay rồi xóa các dấu này",
            )
        };
    }
    Finding {
        line: problem.line,
        column: problem.column,
        ..finding(path, FindingCode::Broken, problem.message)
    }
}

fn manifest(path: &str, bytes: &[u8], findings: &mut Vec<Finding>) {
    let text = String::from_utf8_lossy(bytes);
    match parse::<Manifest>(&text) {
        Ok(manifest) => unknown_keys(path, &text, &manifest.extra, &MANIFEST_KEYS, findings),
        Err(problem) => findings.push(broken(path, bytes, problem)),
    }
}

/// Khóa bắt đầu bằng `x-` là người dùng cố ý ghi thêm.
fn unknown_keys(
    path: &str,
    text: &str,
    extra: &Map<String, Value>,
    known: &[&str],
    findings: &mut Vec<Finding>,
) {
    for key in extra.keys() {
        if key.starts_with("x-") || known.contains(&key.as_str()) {
            continue;
        }
        let message = format!("khóa \"{key}\" app không hiểu, có thể gõ sai");
        findings.push(Finding {
            line: line_of_key(text, key),
            fix: Some(Fix::DropKey { key: key.clone() }),
            ..finding(path, FindingCode::UnknownKey, message)
        });
    }
}

fn variables(item: &Item, findings: &mut Vec<Finding>) {
    let list = match &item.parsed.doc {
        Doc::Environment(doc) => &doc.variables,
        Doc::Collection(doc) => &doc.variables,
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::Dataset(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Mock(_) => {
            return;
        }
    };
    let mut seen = BTreeMap::new();
    for variable in list {
        let is_secret_written = variable.secret
            && variable.vault_item().is_none()
            && variable
                .value
                .as_ref()
                .is_some_and(|value| *value != Value::String(String::new()));
        if is_secret_written {
            let message = format!(
                "biến bí mật \"{}\" có giá trị nằm trong file. Xóa dòng value rồi nhập giá trị trong app",
                variable.name
            );
            findings.push(Finding {
                line: line_of_variable(&item.text, &variable.name, 0),
                ..finding(&item.path, FindingCode::SecretInFile, message)
            });
        }
        if variable.enabled {
            *seen.entry(variable.name.as_str()).or_insert(0) += 1;
        }
    }
    for (name, times) in seen
        .into_iter()
        .filter(|(name, times)| *times > 1 && !name.is_empty())
    {
        let message = format!("biến \"{name}\" khai báo {times} lần, chỉ một dòng có tác dụng");
        findings.push(Finding {
            line: line_of_variable(&item.text, name, 1),
            ..finding(&item.path, FindingCode::DuplicateVariable, message)
        });
    }
}

/// Trả về mọi ID đang dùng, và báo những file dùng lại ID của file đứng trước.
fn duplicates(items: &[Item], findings: &mut Vec<Finding>) -> HashMap<String, Kind> {
    let mut first: HashMap<String, &Item> = HashMap::new();
    let mut ids = HashMap::new();
    for item in items {
        let written = item
            .parsed
            .id
            .as_ref()
            .filter(|_| item.path != "globals.yaml");
        let Some(id) = written else {
            let id = match item.path.as_str() {
                "globals.yaml" => crate::GLOBALS.to_owned(),
                path => id_from(path),
            };
            ids.insert(id, item.kind);
            continue;
        };
        ids.insert(id.clone(), item.kind);
        match first.get(id.as_str()) {
            None => drop(first.insert(id.clone(), item)),
            Some(other) => {
                let message = format!(
                    "dùng chung ID với {}, thường do chép tay một file",
                    other.path
                );
                findings.push(Finding {
                    line: line_of_key(&item.text, "id"),
                    fix: Some(Fix::NewId),
                    ..finding(&item.path, FindingCode::DuplicateId, message)
                });
            }
        }
    }
    ids
}

/// Tên mà công cụ đồng bộ đặt cho bản chép khi hai máy cùng sửa một file.
fn is_sync_copy(stem: &str, siblings: &[&str]) -> bool {
    let lower = stem.to_lowercase();
    if ["conflicted copy", "(conflict", "sync-conflict", "xung đột"]
        .iter()
        .any(|mark| lower.contains(mark))
    {
        return true;
    }
    // iCloud Drive thêm " 2", " 3" cạnh bản gốc. App không bao giờ đặt tên có khoảng trắng.
    stem.rsplit_once(' ').is_some_and(|(original, number)| {
        number.parse::<u32>().is_ok_and(|number| number > 1) && siblings.contains(&original)
    })
}

fn names(files: &[Found], findings: &mut Vec<Finding>) {
    let split = |path: &str| {
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        (dir.to_owned(), name.to_owned())
    };
    let mut folders: BTreeMap<String, Vec<(String, bool)>> = BTreeMap::new();
    for found in files {
        let (dir, name) = split(&found.path);
        folders.entry(dir).or_default().push((name, found.is_dir));
    }
    for (dir, names) in folders {
        let stems: Vec<&str> = names
            .iter()
            .map(|(name, _)| name.strip_suffix(".yaml").unwrap_or(name))
            .collect();
        let mut seen: HashMap<String, &str> = HashMap::new();
        for (name, is_dir) in &names {
            let path = if dir.is_empty() {
                name.clone()
            } else {
                format!("{dir}/{name}")
            };
            let stem = name.strip_suffix(".yaml").unwrap_or(name);
            if !is_dir && is_sync_copy(stem, &stems) {
                let message = "có vẻ là bản chép do công cụ đồng bộ tạo ra khi hai máy cùng sửa. So với bản gốc rồi xóa một bản";
                findings.push(finding(&path, FindingCode::SyncCopy, message));
                continue;
            }
            let clash = seen.insert(name.to_lowercase(), name);
            let message = match clash {
                Some(other) => format!(
                    "trùng tên với {other} trên macOS và Windows, vì hai hệ này không phân biệt hoa thường"
                ),
                None if !is_portable(name) => "Windows không đặt được tên này".to_owned(),
                None => continue,
            };
            let end = if name.ends_with(".yaml") { ".yaml" } else { "" };
            let base = slug(stem);
            let taken: Vec<String> = names.iter().map(|(name, _)| name.to_lowercase()).collect();
            let free = std::iter::once(format!("{base}{end}"))
                .chain((2..100).map(|number| format!("{base}-{number}{end}")))
                .find(|free| !taken.contains(free) && is_portable(free));
            findings.push(Finding {
                // File dữ liệu được dataset gọi bằng đường dẫn, đổi tên một mình nó là đứt nguồn.
                fix: free
                    .filter(|_| !path.starts_with(DATA_FILES))
                    .map(|to| Fix::Rename { to }),
                ..finding(&path, FindingCode::BadFileName, message)
            });
        }
    }
}

/// Áp một cách sửa mà [`lint`] đề nghị cho file `path`, tính từ thư mục workspace.
pub fn apply_fix(root: &Path, path: &str, fix: &Fix) -> Result<(), StoreError> {
    let full = root.join(path);
    let read = || {
        fs::read_to_string(&full).map_err(|source| StoreError::Io {
            path: full.clone(),
            source,
        })
    };
    match fix {
        Fix::NewId => write_atomically(&full, &with_id(&read()?, &new_id())),
        Fix::DropKey { key } => {
            let text = without_key(&read()?, key);
            if let Some(kind) = kind_of(path) {
                // Bỏ theo dòng có thể sai với cách viết lạ, nên chắc chắn file vẫn đọc được.
                parse_file(kind, text.as_bytes()).map_err(|_| {
                    StoreError::Refused(
                        "không bỏ được khóa này một cách an toàn, hãy sửa tay".into(),
                    )
                })?;
            }
            write_atomically(&full, &text)
        }
        Fix::Rename { to } => {
            let target = full.with_file_name(to);
            if to.contains(['/', '\\']) || target.exists() {
                return Err(StoreError::Refused(format!("đã có file tên {to}")));
            }
            fs::rename(&full, &target).map_err(|source| StoreError::Io { path: full, source })
        }
    }
}

/// Thay dòng `id:` ở cấp ngoài cùng, giữ nguyên mọi thứ khác kể cả chú thích.
fn with_id(text: &str, id: &str) -> String {
    let line = format!("id: {id}\n");
    let mut out = String::new();
    let mut done = false;
    for old in text.split_inclusive('\n') {
        if !done && old.starts_with("id:") {
            out.push_str(&line);
            done = true;
        } else {
            out.push_str(old);
        }
    }
    if !done {
        out.insert_str(0, &line);
    }
    out
}

/// Bỏ một khóa ở cấp ngoài cùng cùng mọi dòng thuộc về nó.
fn without_key(text: &str, key: &str) -> String {
    let heads = heads(key);
    let mut inside = false;
    text.split_inclusive('\n')
        .filter(|line| {
            if heads.iter().any(|head| line.starts_with(head)) {
                inside = true;
            } else if inside {
                // Dòng thụt vào, dòng của danh sách và dòng trống vẫn thuộc khóa đó.
                inside = line.starts_with([' ', '\t', '-']) || line.trim().is_empty();
            }
            !inside
        })
        .collect()
}
