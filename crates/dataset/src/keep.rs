//! Chỗ giữ file dữ liệu trong workspace, dùng chung cho app và dòng lệnh.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use s1post_store::DatasetDoc;

use crate::sql;

/// Thư mục trong workspace giữ file dữ liệu được chép vào.
const KEPT: &str = "datasets/files";

/// Đặt file vào `datasets/files` và trả về đường dẫn tính từ `root`. `place` trả về `false` khi tên
/// đó đã thuộc về nội dung khác, và được gọi lại với tên thêm số.
pub fn keep(
    root: &Path,
    name: &str,
    place: impl Fn(&Path) -> io::Result<bool>,
) -> io::Result<String> {
    let name = safe_name(name);
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) => (stem, format!(".{end}")),
        None => (name.as_str(), String::new()),
    };
    fs::create_dir_all(root.join(KEPT))?;
    let mut number = 1;
    loop {
        let name = match number {
            1 => format!("{stem}{end}"),
            _ => format!("{stem}-{number}{end}"),
        };
        let path = format!("{KEPT}/{name}");
        if place(&root.join(&path))? {
            return Ok(path);
        }
        number += 1;
    }
}

/// Chép `from` vào workspace. File cùng tên mà khác nội dung thì bản mới thêm số ở cuối.
pub fn keep_copy(root: &Path, from: &Path, name: &str) -> io::Result<String> {
    keep(root, name, |target| copy_into(from, target))
}

/// `false` khi ở `target` đã có nội dung khác. Dùng làm `place` của [`keep`].
pub fn copy_into(from: &Path, target: &Path) -> io::Result<bool> {
    if target.exists() {
        return same_content(from, target);
    }
    let mut into = match File::options().write(true).create_new(true).open(target) {
        Ok(into) => into,
        // Một liên kết trỏ tới chỗ chưa có file: ghi qua nó là ghi ra ngoài workspace.
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(error),
    };
    let copied = File::open(from).and_then(|mut from| io::copy(&mut from, &mut into));
    if copied.is_err() {
        let _ = fs::remove_file(target);
    }
    copied.map(|_| true)
}

/// Một tên file trơn, không dẫn được ra khỏi thư mục chứa nó. Workspace đi qua Git sang máy khác,
/// nên tên phải mở được cả trên Windows.
pub fn safe_name(name: &str) -> String {
    let barred = |one: char| one.is_control() || "<>:\"/\\|?*".contains(one);
    let name = name.replace(barred, "-");
    let name = name.trim_start_matches('.').trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return "du-lieu.csv".to_owned();
    }
    let stem = name.split('.').next().unwrap_or_default();
    // Windows giữ những tên này cho thiết bị, có đuôi file cũng vậy.
    let device = ["con", "prn", "aux", "nul"]
        .iter()
        .any(|one| stem.eq_ignore_ascii_case(one))
        || matches!(
            stem.to_ascii_lowercase().as_bytes(),
            [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
        );
    if device {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

pub fn same_content(a: &Path, b: &Path) -> io::Result<bool> {
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let (mut left, mut right) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let count = a.read(&mut left)?;
        if count == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..count])?;
        if left[..count] != right[..count] {
            return Ok(false);
        }
    }
}

/// Đổi tên nguồn có ID `source`, sửa luôn tên bảng trong các view. Lỗi thì `doc` không đổi.
pub fn rename_source(doc: &mut DatasetDoc, source: &str, name: &str) -> Result<(), String> {
    let mut renamed = doc.clone();
    let found = renamed.sources.iter_mut().find(|one| one.id == source);
    let found = found.ok_or("dataset không còn nguồn này")?;
    let old = std::mem::replace(&mut found.name, name.to_owned());
    if let Some(problem) = renamed.name_clash() {
        return Err(problem);
    }
    for view in &mut renamed.views {
        view.query = sql::rename(&view.query, &old, name);
    }
    *doc = renamed;
    Ok(())
}
