//! Đọc và ghi từng file.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use super::{Problem, StoreError};
use crate::{CollectionDoc, Doc, EnvironmentDoc, FolderDoc, Kind, LinkPart, RequestDoc, compact};

/// Phần đầu file mà cây cần, đọc riêng để không phụ thuộc vào loại phần tử.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Head {
    kind: Option<String>,
    id: Option<String>,
    order: Option<i64>,
}

/// Các khóa của `Head`, không phải là khóa lạ của người dùng.
const HEAD_KEYS: [&str; 3] = ["kind", "id", "order"];

pub(super) struct Loaded {
    pub id: Option<String>,
    pub order: Option<i64>,
    pub doc: Doc,
}

/// `place` là loại phần tử suy ra từ chỗ đặt file. File trong collection thì phải xem khóa `kind`.
pub(super) fn decode(place: Kind, bytes: &[u8]) -> Result<Loaded, Problem> {
    let text = std::str::from_utf8(bytes).map_err(|_| Problem {
        message: "file không phải chữ UTF-8".into(),
        line: None,
        column: None,
    })?;
    let head: Head = parse(text)?;
    if let (Kind::Request, Some(kind)) = (place, head.kind.as_deref())
        && kind != "request"
    {
        return Err(Problem {
            message: format!("bản app này chưa mở được loại \"{kind}\""),
            line: None,
            column: None,
        });
    }
    let mut doc = match place {
        Kind::Collection => Doc::Collection(parse::<CollectionDoc>(text)?),
        Kind::Folder => Doc::Folder(parse::<FolderDoc>(text)?),
        Kind::Request => Doc::Request(Box::new(parse::<RequestDoc>(text)?)),
        Kind::Environment => Doc::Environment(parse::<EnvironmentDoc>(text)?),
    };
    for key in HEAD_KEYS {
        doc.extra_mut().shift_remove(key);
    }
    if let Doc::Request(doc) = &mut doc {
        // Phần nào người dùng tự ghi vào file thì là viết riêng, dù quên khai trong `own`.
        doc.claim_differences(&RequestDoc::default());
        doc.link = doc.link.take().filter(|link| !link.to.trim().is_empty());
    }
    Ok(Loaded {
        id: head.id.filter(|id| !id.trim().is_empty()),
        order: head.order,
        doc,
    })
}

pub(super) fn parse<T: DeserializeOwned>(text: &str) -> Result<T, Problem> {
    serde_saphyr::from_str(text).map_err(|error| {
        let place = error.location();
        let whole = error.to_string();
        let first = whole.lines().next().unwrap_or_default();
        // Bỏ phần "error: line 1 column 7:" vì dòng và cột đã có chỗ riêng.
        let reason = first
            .strip_prefix("error: line ")
            .and_then(|rest| rest.split_once(": "))
            .map_or(first, |(_, reason)| reason);
        Problem {
            message: hint(text, place.map(|at| at.line())).unwrap_or_else(|| reason.to_owned()),
            line: place.map(|at| at.line()),
            column: place.map(|at| at.column()),
        }
    })
}

/// Lỗi hay gặp nhất khi sửa tay: YAML hiểu `{{` không có dấu nháy là một object.
fn hint(text: &str, line: Option<u64>) -> Option<String> {
    let at = usize::try_from(line?).ok()?.checked_sub(1)?;
    let (_, value) = text.lines().nth(at)?.split_once(':')?;
    value
        .trim_start()
        .starts_with("{{")
        .then(|| "giá trị bắt đầu bằng {{ phải đặt trong dấu nháy".into())
}

/// Nội dung file: loại, ID và tên đứng đầu cho dễ đọc, phần còn lại theo thứ tự khai báo.
pub(super) fn encode(id: &str, order: i64, doc: &Doc) -> Result<String, StoreError> {
    let Value::Object(mut rest) = compact::to_value(&without_secrets(doc)).map_err(unwritable)?
    else {
        return Err(StoreError::Refused("phần tử không có nội dung".into()));
    };
    if let Doc::Request(doc) = doc
        && let Some(link) = &doc.link
    {
        let followed = LinkPart::ALL.iter().filter(|part| !link.own.contains(part));
        for key in followed.flat_map(|part| part.keys()) {
            rest.shift_remove(*key);
        }
    }
    let mut map = Map::new();
    for key in ["kind", "name"] {
        if let Some(value) = rest.shift_remove(key) {
            map.insert(key.into(), value);
        }
        if key == "kind" {
            map.insert("id".into(), id.into());
        }
    }
    map.insert("order".into(), order.into());
    map.extend(rest);
    to_yaml(&map)
}

/// Chốt chặn cuối cùng: giá trị bí mật không được nằm trong file, dù nơi gọi có quên.
fn without_secrets(doc: &Doc) -> Doc {
    let mut doc = doc.clone();
    let variables = match &mut doc {
        Doc::Collection(doc) => &mut doc.variables,
        Doc::Environment(doc) => &mut doc.variables,
        Doc::Folder(_) | Doc::Request(_) => return doc,
    };
    for variable in variables.iter_mut().filter(|variable| variable.secret) {
        variable.value = None;
    }
    doc
}

pub(super) fn to_yaml<T: Serialize>(value: &T) -> Result<String, StoreError> {
    serde_saphyr::to_string(value).map_err(unwritable)
}

pub(super) fn unwritable(error: impl std::fmt::Display) -> StoreError {
    StoreError::Refused(format!("không ghi được dạng YAML: {error}"))
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, StoreError> {
    fs::read(path).map_err(at(path))
}

/// Tên ẩn, chưa ai dùng, cho thứ đang ghi dở trong `dir`. Lúc đọc workspace nó bị bỏ qua.
pub(super) fn draft(dir: &Path) -> PathBuf {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".s1post-{}-{number}.tmp", process::id()))
}

/// Ghi ra file tạm rồi đổi tên, để mất điện giữa chừng không để lại file cụt.
pub(super) fn write(path: &Path, text: &str) -> Result<(), StoreError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    make_dir(dir)?;
    let draft = draft(dir);
    let save = || {
        let mut file = fs::File::create(&draft)?;
        io::Write::write_all(&mut file, text.as_bytes())?;
        if let Ok(meta) = fs::metadata(path) {
            // File đang có quyền riêng thì giữ nguyên quyền đó.
            fs::set_permissions(&draft, meta.permissions())?;
            // Chỉ cần đợi đĩa ghi xong khi có nội dung cũ để mất. Đợi cả với file mới thì nhập một
            // collection lớn mất hàng chục giây.
            file.sync_all()?;
        }
        fs::rename(&draft, path)
    };
    save().map_err(|source| {
        let _ = fs::remove_file(&draft);
        at(path)(source)
    })
}

/// Xóa hẳn file hoặc thư mục.
pub(super) fn discard(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

pub(super) fn make_dir(path: &Path) -> Result<(), StoreError> {
    fs::create_dir_all(path).map_err(at(path))
}

/// Chuyển file hoặc thư mục, kể cả sang ổ đĩa khác.
pub(super) fn relocate(from: &Path, to: &Path) -> Result<(), StoreError> {
    if let Some(dir) = to.parent() {
        make_dir(dir)?;
    }
    match fs::rename(from, to) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy(from, to).map_err(at(to))?;
            discard(from).map_err(at(from))
        }
        result => result.map_err(at(from)),
    }
}

pub(super) fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return fs::copy(from, to).map(drop);
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

pub(super) fn at(path: &Path) -> impl FnOnce(io::Error) -> StoreError {
    let path = PathBuf::from(path);
    move |source| StoreError::Io { path, source }
}

/// Dấu nhận ra nội dung đã đổi. Chỉ so trong một lần chạy app nên không cần hàm băm bền.
pub(super) fn revision(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
