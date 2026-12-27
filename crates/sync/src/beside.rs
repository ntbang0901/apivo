//! Monitor và file định nghĩa gRPC dưới dạng phần tử đồng bộ. Chúng không nằm trong cây, nên đứng ở
//! cấp ngoài cùng và có loại riêng.

use std::{fs, path::Path, time::SystemTime};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use s1post_store::{Content, StoreError, Workspace};
use serde_json::Value;

use crate::{Node, state::Reason};

/// Một thứ nằm ngoài cây đang có trên máy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beside {
    Monitor,
    /// Đường dẫn tính từ gốc workspace.
    File(String),
}

impl Beside {
    /// Nội dung đang nằm trên đĩa.
    pub(crate) fn content(&self, ws: &Workspace, id: &str) -> Option<Content> {
        match self {
            Self::Monitor => ws.raw_monitor(id).ok().flatten(),
            Self::File(path) => read_file(path, &ws.shared_file(path).ok()?),
        }
    }

    /// Bỏ khỏi workspace, giữ một bản trong `trash`.
    pub(crate) fn discard(
        &self,
        ws: &mut Workspace,
        id: &str,
        trash: &Path,
    ) -> Result<(), StoreError> {
        let folder = trash.join(s1post_store::new_id());
        let keep = |name: &str, bytes: &[u8]| {
            let path = folder.join(name);
            fs::create_dir_all(&folder)
                .and_then(|()| fs::write(&path, bytes))
                .map_err(|source| StoreError::Io { path, source })
        };
        match self {
            Self::Monitor => {
                let (text, _) = ws.take_monitor(id)?;
                keep("monitor.yaml", text.as_bytes())
            }
            Self::File(path) => {
                let on_disk = ws.shared_file(path)?;
                let bytes = fs::read(&on_disk).map_err(|source| StoreError::Io {
                    path: on_disk,
                    source,
                })?;
                keep(path.rsplit('/').next().unwrap_or(path), &bytes)?;
                ws.remove_shared(path)
            }
        }
    }
}

/// Loại của phần tử giữ một file định nghĩa. `name` là đường dẫn tính từ gốc workspace.
pub const FILE: &str = "file";
/// Lớn hơn thế này thì không đọc vào bộ nhớ.
const MOST_BYTES: u64 = 16 << 20;
/// Thay cho nội dung của file lớn quá: nó ghi cỡ file, và phần tử mang nó không bao giờ được gửi.
pub(crate) const TOO_LARGE: &str = "tooLarge";

/// Cùng một đường dẫn thì cùng ID trên mọi máy. Không phân biệt hoa thường, vì ổ đĩa của macOS và
/// Windows coi đó là một file.
pub fn file_id(path: &str) -> String {
    let name = path.to_lowercase();
    let id = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, name.as_bytes());
    format!("file-{}", id.simple())
}

pub(crate) fn file_path(content: &Content) -> Option<&str> {
    content.get("name").and_then(Value::as_str)
}

/// File chữ đi dưới dạng chữ để hai bên sửa hai dòng khác nhau thì ghép được, còn lại đi dưới dạng
/// byte.
pub(crate) fn file_content(path: &str, bytes: &[u8]) -> Content {
    let is_text = path == s1post_store::SHARED_FILE
        || [
            ".proto", ".csv", ".tsv", ".json", ".jsonl", ".ndjson", ".js", ".txt", ".sql",
        ]
        .iter()
        .any(|end| path.ends_with(end));
    let text = std::str::from_utf8(bytes).ok().filter(|_| is_text);
    let (key, value) = match text {
        Some(text) => ("text", text.to_owned()),
        None => ("data", STANDARD.encode(bytes)),
    };
    Content::from_iter([
        ("kind".to_owned(), FILE.into()),
        ("name".to_owned(), path.into()),
        (key.to_owned(), value.into()),
    ])
}

pub(crate) fn file_bytes(content: &Content) -> Option<Vec<u8>> {
    let field = |key: &str| content.get(key).and_then(Value::as_str);
    match field("text") {
        Some(text) => Some(text.as_bytes().to_vec()),
        None => STANDARD.decode(field("data")?).ok(),
    }
}

/// Đọc file đang nằm ở `path`. `None` là không đọc được.
pub(crate) fn read_file(path: &str, on_disk: &Path) -> Option<Content> {
    let size = fs::metadata(on_disk).ok()?.len();
    if size > MOST_BYTES {
        return Some(Content::from_iter([
            ("kind".to_owned(), FILE.into()),
            ("name".to_owned(), path.into()),
            (TOO_LARGE.to_owned(), size.into()),
        ]));
    }
    Some(file_content(path, &fs::read(on_disk).ok()?))
}

pub(crate) fn stamp(on_disk: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(on_disk).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Server đưa về một phần tử file mà máy này không ghi được: đường dẫn không an toàn, ID không khớp
/// với đường dẫn, hoặc thiếu nội dung.
pub(crate) fn misfit_file(id: &str, node: &Node) -> Option<Reason> {
    let fits = file_path(&node.content)
        .is_some_and(|path| s1post_store::is_shared_path(path) && file_id(path) == id);
    (!fits || file_bytes(&node.content).is_none()).then_some(Reason::NotTaken)
}
