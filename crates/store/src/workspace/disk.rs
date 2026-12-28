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

use super::{Problem, StoreError, yaml_errors};
use crate::{
    CollectionDoc, DatasetDoc, Doc, EnvironmentDoc, FolderDoc, GrpcDoc, Kind, LinkPart, MockDoc,
    RequestDoc, WebSocketDoc, compact,
};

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
    let kind = match head.kind.as_deref() {
        Some(name) if place.is_item() => item_kind(name).ok_or_else(|| Problem {
            message: format!("bản app này chưa mở được loại \"{name}\""),
            line: None,
            column: None,
        })?,
        _ if place.is_item() => Kind::Request,
        _ => place,
    };
    let mut doc = match kind {
        Kind::Collection => Doc::Collection(parse::<CollectionDoc>(text)?),
        Kind::Folder => Doc::Folder(parse::<FolderDoc>(text)?),
        Kind::Request => Doc::Request(Box::new(parse::<RequestDoc>(text)?)),
        Kind::Environment => Doc::Environment(parse::<EnvironmentDoc>(text)?),
        Kind::Dataset => Doc::Dataset(Box::new(parse::<DatasetDoc>(text)?)),
        Kind::WebSocket => Doc::WebSocket(Box::new(parse::<WebSocketDoc>(text)?)),
        Kind::Grpc => Doc::Grpc(Box::new(parse::<GrpcDoc>(text)?)),
        Kind::Mock => Doc::Mock(Box::new(parse::<MockDoc>(text)?)),
    };
    for key in HEAD_KEYS {
        doc.extra_mut().shift_remove(key);
    }
    if let Doc::Request(doc) = &mut doc {
        // Phần nào người dùng tự ghi vào file thì là viết riêng, dù quên khai trong `own`.
        doc.claim_differences(&[&RequestDoc::default()]);
        doc.link = doc.link.take().filter(|link| !link.to.trim().is_empty());
    }
    Ok(Loaded {
        id: head.id.filter(|id| !id.trim().is_empty()),
        order: head.order,
        doc,
    })
}

/// Loại của một file lá trong collection theo khóa `kind` của nó.
fn item_kind(name: &str) -> Option<Kind> {
    let kind: Option<Kind> = serde_json::from_value(Value::from(name)).ok();
    kind.filter(|kind| kind.is_item())
}

/// Loại của một file không đọc được, đoán từ dòng `kind:` còn đọc được. Nhờ vậy file đang hỏng dở,
/// chẳng hạn còn dấu xung đột của Git, vẫn hiện đúng loại của nó.
pub(super) fn readable_kind(place: Kind, bytes: &[u8]) -> Kind {
    if !place.is_item() {
        return place;
    }
    let text = String::from_utf8_lossy(bytes);
    let written = text.lines().find_map(|line| line.strip_prefix("kind:"));
    let name = written.map(|name| name.trim().trim_matches(['"', '\'']));
    name.and_then(item_kind).unwrap_or(Kind::Request)
}

pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> Result<T, Problem> {
    serde_saphyr::from_str(text).map_err(|error| {
        if let Some(problem) = conflict(text) {
            return problem;
        }
        let place = error.location();
        let whole = error.to_string();
        let first = whole.lines().next().unwrap_or_default();
        // Bỏ phần "error: line 1 column 7:" vì dòng và cột đã có chỗ riêng.
        let reason = first
            .strip_prefix("error: line ")
            .and_then(|rest| rest.split_once(": "))
            .map_or(first, |(_, reason)| reason);
        // Lời khuyên cho người viết code, không phải cho người sửa file.
        let reason = reason
            .split_once(", set DuplicateKeyPolicy")
            .map_or(reason, |(reason, _)| reason);
        Problem {
            message: hint(text, place.map(|at| at.line())).unwrap_or_else(|| {
                yaml_errors::explain(reason, place.map(|at| (at.line(), at.column())))
            }),
            line: place.map(|at| at.line()),
            column: place.map(|at| at.column()),
        }
    })
}

/// Dấu Git còn trong file thì nói thẳng, thay cho lỗi cú pháp khó hiểu mà nó gây ra.
fn conflict(text: &str) -> Option<Problem> {
    let marked = |mark| text.lines().position(|line| line.starts_with(mark));
    let start = marked("<<<<<<< ")?;
    marked(">>>>>>> ")?;
    Some(Problem {
        message: "file đang xung đột Git: giữ một bản rồi xóa các dòng đánh dấu (<<<<<<<, =======, >>>>>>>)"
            .into(),
        line: u64::try_from(start + 1).ok(),
        column: Some(1),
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

/// Chữ YAML của một file dataset, hoặc chỗ sai của nó.
pub(super) fn dataset_in(text: &str) -> Result<DatasetDoc, Problem> {
    parse(text)
}

/// Nội dung file: loại, ID và tên đứng đầu cho dễ đọc, phần còn lại theo thứ tự khai báo.
pub(super) fn encode(id: &str, order: i64, doc: &Doc) -> Result<String, StoreError> {
    if let Doc::Dataset(doc) = doc
        && let Some(problem) = doc.name_clash()
    {
        return Err(StoreError::Refused(problem));
    }
    let mut written = without_secrets(doc);
    // Code nằm ở các file `.js` cạnh bên.
    if let Doc::Mock(mock) = &mut written {
        mock.helpers = None;
        mock.scenarios.iter_mut().for_each(|one| one.code = None);
    }
    let Value::Object(mut rest) = compact::to_value(&written).map_err(unwritable)? else {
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

/// [`decode`] cho nơi ngoài cây: ID, thứ tự và nội dung.
pub(crate) fn read_item(
    place: Kind,
    bytes: &[u8],
) -> Result<(Option<String>, Option<i64>, Doc), Problem> {
    let loaded = decode(place, bytes)?;
    Ok((loaded.id, loaded.order, loaded.doc))
}

/// [`encode`] cho nơi ngoài cây.
pub(crate) fn item_text(id: &str, order: i64, doc: &Doc) -> Result<String, StoreError> {
    encode(id, order, doc)
}

/// Nội dung như trong file, bỏ những khóa mà người dùng không tự sửa.
pub fn as_yaml(doc: &Doc) -> Result<String, StoreError> {
    let Value::Object(mut map) = compact::to_value(&without_secrets(doc)).map_err(unwritable)?
    else {
        return Ok(String::new());
    };
    map.shift_remove("kind");
    to_yaml(&map)
}

/// Chốt chặn cuối cùng: giá trị bí mật không được nằm trong file, dù nơi gọi có quên.
fn without_secrets(doc: &Doc) -> Doc {
    let mut doc = doc.clone();
    let variables = match &mut doc {
        Doc::Collection(doc) => &mut doc.variables,
        Doc::Environment(doc) => &mut doc.variables,
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::Dataset(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Mock(_) => {
            return doc;
        }
    };
    for variable in variables.iter_mut().filter(|variable| variable.secret) {
        if variable.vault_item().is_none() {
            variable.value = None;
        }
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
pub fn write(path: &Path, text: &str) -> Result<(), StoreError> {
    let draft = prepare(path, text, Flush::Now)?;
    fs::rename(&draft, path).map_err(|source| {
        let _ = fs::remove_file(&draft);
        at(path)(source)
    })
}

/// Lúc nào thì chắc chắn chữ đã nằm trên đĩa, không còn trong bộ nhớ đệm của ổ.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Flush {
    Now,
    /// Ghi xong mọi file rồi gọi [`flush`] một lần. Trên macOS mỗi lần ép ổ đĩa xả bộ nhớ đệm mất chừng
    /// 5 ms và không làm song song được, nên ép theo từng file thì vài nghìn file mất nửa phút.
    Later,
}

/// Cờ `O_SYNC` của macOS: ghi thẳng tới ổ đĩa, nhưng chưa ép ổ xả bộ nhớ đệm.
#[cfg(target_os = "macos")]
const WRITE_THROUGH: i32 = 0x80;

/// Ép ổ đĩa xả bộ nhớ đệm, trong đó có mọi file đã ghi với [`Flush::Later`].
pub(super) fn flush(path: &Path) -> Result<(), StoreError> {
    let file = fs::File::open(path).map_err(at(path))?;
    file.sync_all().map_err(at(path))
}

/// Ghi nội dung mới ra một file tạm nằm cạnh `path`, chưa đụng tới `path`.
pub(super) fn prepare(path: &Path, text: &str, when: Flush) -> Result<PathBuf, StoreError> {
    prepare_bytes(path, text.as_bytes(), when)
}

pub(super) fn prepare_bytes(path: &Path, bytes: &[u8], when: Flush) -> Result<PathBuf, StoreError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    make_dir(dir)?;
    let draft = draft(dir);
    let save = || {
        let mut options = fs::File::options();
        options.write(true).create(true).truncate(true);
        #[cfg(target_os = "macos")]
        if when == Flush::Later {
            std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, WRITE_THROUGH);
        }
        let mut file = options.open(&draft)?;
        io::Write::write_all(&mut file, bytes)?;
        if let Ok(meta) = fs::metadata(path) {
            // File đang có quyền riêng thì giữ nguyên quyền đó.
            fs::set_permissions(&draft, meta.permissions())?;
            // Chỉ cần đợi đĩa ghi xong khi có nội dung cũ để mất. Đợi cả với file mới thì nhập một
            // collection lớn mất hàng chục giây.
            if when == Flush::Now || cfg!(not(target_os = "macos")) {
                file.sync_all()?;
            }
        }
        Ok(())
    };
    match save() {
        Ok(()) => Ok(draft),
        Err(source) => {
            let _ = fs::remove_file(&draft);
            Err(at(path)(source))
        }
    }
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
