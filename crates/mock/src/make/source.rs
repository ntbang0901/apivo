//! Sinh lại code từ nguồn ghi trong mock, và cho biết code đang có đã bị sửa tay chưa.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use s1post_exchange::Beside;
use s1post_model::Collection;
use s1post_spec::{ApiOperation, operations};
use s1post_store::{
    MockDoc, MockFrom, MockHelper, MockSourceKind, Workspace, collection_from_model,
};

use super::{Made, Origin, Table, code_hash, collection_operations, make, table, tree_operations};

/// File nguồn lớn hơn chừng này thì không đọc.
const LARGEST: u64 = 64 << 20;
const HELPER: &str = "rest";

pub fn is_link(source: &str) -> bool {
    source.starts_with("http://") || source.starts_with("https://")
}

/// Đường dẫn ghi trong mock: tương đối là tính từ thư mục workspace.
pub fn source_path(root: &Path, source: &str) -> PathBuf {
    match (source.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => root.join(source),
    }
}

/// Đường dẫn để ghi vào mock: file nằm trong workspace thì ghi tương đối, để máy khác kéo về vẫn đọc được.
pub fn stored_path(root: &Path, path: &Path) -> String {
    let full = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let kept = full.strip_prefix(&root).unwrap_or(&full);
    kept.to_string_lossy().into_owned()
}

/// File ngoài workspace này có được đọc không. Đường dẫn đưa vào là đường thật, đã gỡ lối tắt.
pub type MayRead<'a> = &'a dyn Fn(&Path) -> bool;

/// Mock có thể đến từ repo của người khác, và code sinh ra mang theo nội dung file. Nên file ngoài
/// workspace chỉ được đọc khi người dùng máy này đã cho.
pub(super) fn allowed(root: &Path, path: &Path, may_read: MayRead<'_>) -> Result<(), String> {
    let shown = path.display();
    let real = path
        .canonicalize()
        .map_err(|_| format!("không còn đọc được file {shown}"))?;
    let inside = root.canonicalize().is_ok_and(|root| real.starts_with(root));
    if inside || may_read(&real) {
        return Ok(());
    }
    Err(format!(
        "file {shown} nằm ngoài workspace và chưa được cho đọc trên máy này"
    ))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let shown = path.display();
    let meta = fs::metadata(path).map_err(|_| format!("không còn đọc được file {shown}"))?;
    if !meta.is_file() || meta.len() > LARGEST {
        return Err(format!("{shown} không phải file, hoặc lớn hơn 64 MB"));
    }
    fs::read(path).map_err(|error| format!("không đọc được {shown}: {error}"))
}

/// Đọc file mà đặc tả nhắc tới, không ra ngoài `limit`.
struct Folder {
    dir: PathBuf,
    limit: PathBuf,
}

impl Beside for Folder {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let path = self.dir.join(reference).canonicalize()?;
        if !path.starts_with(&self.limit) {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        read(&path).map_err(io::Error::other)
    }
}

/// Phần cạnh một đặc tả được đọc: cả workspace khi file nằm trong đó, không thì thư mục của file.
fn beside(root: &Path, file: &Path) -> Folder {
    let full = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let dir = full(file.parent().unwrap_or(root));
    let root = full(root);
    let limit = if dir.starts_with(&root) {
        root
    } else {
        dir.clone()
    };
    Folder { dir, limit }
}

struct Alone;

impl Beside for Alone {
    fn read(&self, _: &str) -> io::Result<Vec<u8>> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

/// Code từ một đặc tả đã đọc được. `file` trống là nội dung dán vào hay tải từ link.
pub fn from_spec(
    root: &Path,
    bytes: &[u8],
    file: Option<&Path>,
    from: &MockFrom,
) -> Result<Made, String> {
    let described = match file {
        Some(file) => operations(bytes, &beside(root, file)),
        None => operations(bytes, &Alone),
    };
    let described = described.map_err(|error| error.message)?;
    if described.operations.is_empty() {
        return Err("tài liệu không khai operation nào".into());
    }
    let title = if described.title.is_empty() {
        "tài liệu API".into()
    } else {
        described.title
    };
    Ok(make(
        &title,
        Origin::Operations(&described.operations),
        from.mode,
    ))
}

fn from_files(root: &Path, from: &MockFrom, may_read: MayRead<'_>) -> Result<Made, String> {
    let tables: Vec<Table> = from
        .source
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let path = source_path(root, line);
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let is_json = path
                .extension()
                .is_some_and(|end| end.eq_ignore_ascii_case("json"));
            allowed(root, &path, may_read)?;
            table(&name, &read(&path)?, is_json)
        })
        .collect::<Result<_, _>>()?;
    if tables.is_empty() {
        return Err("chưa chọn file dữ liệu nào".into());
    }
    let names: Vec<&str> = tables.iter().map(|one| one.name.as_str()).collect();
    let title = format!("bảng {}", names.join(", "));
    let name = tables[0].name.clone();
    Ok(from_tables(&title, name, &tables, from))
}

fn from_tables(title: &str, name: String, tables: &[Table], from: &MockFrom) -> Made {
    let made = make(title, Origin::Tables(tables), from.mode);
    Made { name, ..made }
}

/// Tên và các operation của một file collection Postman.
fn from_file(path: &Path) -> Result<(String, Vec<ApiOperation>), String> {
    let collection = Collection::parse(&read(path)?)
        .map_err(|error| format!("không đọc được collection {}: {error}", path.display()))?;
    let tree = collection_from_model(&collection);
    Ok((collection.name, tree_operations(&tree)))
}

/// Phần của nguồn mà người gọi đọc hộ, vì việc đó chậm hoặc cần thứ crate này không có.
#[derive(Debug)]
pub enum Fetched {
    Nothing,
    /// Tài liệu tải từ link.
    Document(Vec<u8>),
    /// Các bảng của dataset tên `name`.
    Tables {
        name: String,
        tables: Vec<Table>,
    },
}

/// Sinh code theo `from`.
pub fn from_source(
    files: &Workspace,
    from: &MockFrom,
    fetched: &Fetched,
    may_read: MayRead<'_>,
) -> Result<Made, String> {
    let root = files.root();
    match from.kind {
        MockSourceKind::Collection => {
            let (name, operations) = match files.get(&from.source) {
                Ok(entry) => (
                    entry.doc.name().to_owned(),
                    collection_operations(files, &from.source),
                ),
                // Không phải ID trong workspace thì là file collection, như khi sinh bằng dòng lệnh.
                Err(_) => {
                    let path = source_path(root, &from.source);
                    if !path.is_file() {
                        return Err("collection nguồn của mock không còn".into());
                    }
                    allowed(root, &path, may_read)?;
                    from_file(&path)?
                }
            };
            if operations.is_empty() {
                return Err("collection nguồn chưa có request nào".into());
            }
            let title = format!("collection «{name}»");
            let made = make(&title, Origin::Operations(&operations), from.mode);
            Ok(Made { name, ..made })
        }
        MockSourceKind::Spec => match fetched {
            Fetched::Document(bytes) => from_spec(root, bytes, None, from),
            _ if from.source.is_empty() || is_link(&from.source) => {
                Err("chưa tải được tài liệu nguồn".into())
            }
            _ => {
                let path = source_path(root, &from.source);
                allowed(root, &path, may_read)?;
                from_spec(root, &read(&path)?, Some(&path), from)
            }
        },
        MockSourceKind::Rows => from_files(root, from, may_read),
        MockSourceKind::Dataset => match fetched {
            Fetched::Tables { name, tables } => {
                let title = format!("dataset «{name}»");
                Ok(from_tables(&title, name.clone(), tables, from))
            }
            _ => Err("chưa đọc được dataset nguồn".into()),
        },
        MockSourceKind::Sample => Ok(make("Giỏ hàng", Origin::Cart, from.mode)),
    }
}

/// Dấu của hai file sinh ra như đang có trong mock.
fn current_hash(doc: &MockDoc) -> String {
    let main = doc.default_scenario().and_then(|one| one.code.as_deref());
    let helpers = doc.helpers.iter().flatten();
    let rest = helpers
        .filter(|one| one.name == HELPER)
        .map(|one| one.code.as_str())
        .next();
    code_hash(main.unwrap_or_default(), rest.unwrap_or_default())
}

/// Nguồn so với code đang có.
#[derive(Debug, PartialEq, Eq)]
pub enum Freshness {
    /// Nguồn không đổi kể từ lần sinh trước.
    Current,
    /// Nguồn đã đổi, code chưa ai sửa.
    Untouched,
    /// Nguồn đã đổi, code cũng đã sửa tay.
    Edited,
}

pub fn freshness(doc: &MockDoc, made: &Made) -> Freshness {
    let known = doc.from.as_ref().map_or("", |from| from.hash.as_str());
    let new = made.hash();
    let now = current_hash(doc);
    if new == known || new == now {
        Freshness::Current
    } else if now == known {
        Freshness::Untouched
    } else {
        Freshness::Edited
    }
}

/// Đặt code vừa sinh vào kịch bản mặc định và `lib/rest.js`. Kịch bản khác giữ nguyên.
pub fn apply(doc: &mut MockDoc, made: &Made) {
    write(doc, &made.main, Some(&made.rest));
    if let Some(from) = &mut doc.from {
        from.hash = made.hash();
    }
}

/// Đặt code vào kịch bản mặc định, và `lib/rest.js` khi có.
pub fn write(doc: &mut MockDoc, main: &str, rest: Option<&str>) {
    let name = doc.default_scenario().map(|one| one.name.clone());
    if let Some(scenario) = doc
        .scenarios
        .iter_mut()
        .find(|one| Some(&one.name) == name.as_ref())
    {
        scenario.code = Some(main.to_owned());
    }
    let Some(rest) = rest else { return };
    let helpers = doc.helpers.get_or_insert_default();
    match helpers.iter_mut().find(|one| one.name == HELPER) {
        Some(helper) => rest.clone_into(&mut helper.code),
        None => helpers.push(MockHelper {
            name: HELPER.into(),
            code: rest.into(),
        }),
    }
}
