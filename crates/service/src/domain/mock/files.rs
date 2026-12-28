//! File cạnh mock mà app không sửa: dữ liệu trong `data/` và code dùng chung trong `mocks/_lib/`.

use std::{fs, path::Path};

use s1post_store::Doc;
use serde::Serialize;
use ts_rs::TS;

use super::{MockId, make::refused};
use crate::{ApiError, ctx::Ctx};

/// File dài hơn chừng này thì chỉ hiện phần đầu.
const SHOWN: usize = 100 << 10;
const MOST: usize = 200;

#[derive(Serialize, TS)]
pub(super) struct MockFile {
    /// Như `require` trong code viết: `data/…` hoặc `../_lib/…`.
    name: String,
    path: String,
    #[ts(type = "number")]
    size: u64,
    /// `null` khi không phải chữ.
    text: Option<String>,
}

fn listed(dir: &Path, prefix: &str, found: &mut Vec<MockFile>) {
    // Repo của người khác có thể đặt `data` thành lối tắt tới thư mục riêng trên máy.
    if !fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir()) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        // Symlink có thể dẫn ra ngoài mock, mà `require` cũng không đi theo.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if kind.is_dir() {
            listed(&entry.path(), &format!("{name}/"), found);
        } else if kind.is_file() && found.len() < MOST {
            let size = entry.metadata().map_or(0, |meta| meta.len());
            let text = shown(&entry.path());
            found.push(MockFile {
                name,
                path: entry.path().to_string_lossy().into_owned(),
                size,
                text,
            });
        }
    }
}

fn shown(path: &Path) -> Option<String> {
    use std::io::Read;

    let mut bytes = Vec::new();
    let file = fs::File::open(path).ok()?;
    file.take(SHOWN as u64).read_to_end(&mut bytes).ok()?;
    match String::from_utf8(bytes) {
        Ok(text) => Some(text),
        // Cắt giữa một ký tự thì bỏ phần dở.
        Err(error) if error.utf8_error().error_len().is_none() => {
            let end = error.utf8_error().valid_up_to();
            String::from_utf8(error.into_bytes()[..end].to_vec()).ok()
        }
        Err(_) => None,
    }
}

pub(super) async fn files(ctx: Ctx, params: MockId) -> Result<Vec<MockFile>, ApiError> {
    ctx.files(move |files| {
        let entry = files.get(&params.mock)?;
        let (Doc::Mock(_), Some(home)) = (entry.doc.as_ref(), entry.path.parent()) else {
            return Err(refused("this is not a mock"));
        };
        let mut found = vec![];
        listed(&home.join("data"), "data/", &mut found);
        listed(&home.with_file_name("_lib"), "../_lib/", &mut found);
        Ok(found)
    })
    .await
}
