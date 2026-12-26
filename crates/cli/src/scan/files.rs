//! Những file `s1post scan` phải xét, và cách đọc chúng.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};
use s1post_git::Git;
use s1post_scan::{Context, IGNORE_FILE};

/// File lớn hơn thì là dữ liệu chứ không phải cấu hình hay mã.
const LIMIT: u64 = 10 * 1024 * 1024;
/// Thư mục do công cụ tạo ra, chỉ bỏ khi không có Git để hỏi.
const GENERATED: [&str; 3] = [".git", "node_modules", "target"];
const CODE: [&str; 12] = [
    "c", "cs", "go", "java", "js", "jsx", "kt", "php", "py", "rs", "ts", "tsx",
];

pub enum Read {
    Text(Vec<u8>),
    /// Quá lớn hoặc không phải chữ.
    Skipped,
}

pub fn read(path: &Path) -> io::Result<Read> {
    let found = fs::symlink_metadata(path)?;
    // Git chỉ lưu đích của lối tắt, không lưu nội dung nó trỏ tới.
    if !found.is_file() || found.len() > LIMIT {
        return Ok(Read::Skipped);
    }
    let bytes = fs::read(path)?;
    Ok(if bytes.contains(&0) {
        Read::Skipped
    } else {
        Read::Text(bytes)
    })
}

/// Trong repo thì là những file có thể vào commit, vì file Git đang bỏ qua như `.env` không lộ đi đâu.
pub fn under(dir: &Path) -> Result<Vec<PathBuf>> {
    let tracked = Git::repo_of(dir).and_then(|_| tracked(dir));
    // Danh sách trống có thể vì cả thư mục đang bị bỏ qua, mà người dùng đã gọi tên nó.
    let mut found = match tracked.filter(|files| !files.is_empty()) {
        Some(files) => files,
        None => every(dir)?,
    };
    // Danh sách bỏ qua chỉ có mã băm, mà mã băm trông như khóa.
    found.retain(|path| path.file_name().is_some_and(|name| name != IGNORE_FILE));
    found.sort();
    found.dedup();
    Ok(found)
}

fn tracked(dir: &Path) -> Option<Vec<PathBuf>> {
    let mut command = s1post_git::command();
    command.arg("-C").arg(dir).args([
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ]);
    let listed = command.output().ok().filter(|done| done.status.success())?;
    let names = listed.stdout.split(|&byte| byte == 0);
    let files = names.filter(|name| !name.is_empty());
    Some(
        files
            .map(|name| dir.join(String::from_utf8_lossy(name).as_ref()))
            // Thư mục con là repo khác thì Git chỉ nêu tên nó.
            .filter(|path| !path.is_dir())
            .collect(),
    )
}

fn every(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut found = vec![];
    let mut left = vec![dir.to_owned()];
    while let Some(dir) = left.pop() {
        let context = || format!("không đọc được {}", dir.display());
        for entry in fs::read_dir(&dir).with_context(context)? {
            let entry = entry.with_context(context)?;
            let kind = entry.file_type().with_context(context)?;
            if kind.is_file() {
                found.push(entry.path());
            } else if kind.is_dir() && GENERATED.iter().all(|name| entry.file_name() != *name) {
                left.push(entry.path());
            }
        }
    }
    Ok(found)
}

/// Trong mã nguồn, `token = getToken()` không phải bí mật.
pub fn context_of(extension: Option<&str>) -> Context<'static> {
    if extension.is_some_and(|extension| CODE.contains(&extension)) {
        Context::Code
    } else {
        Context::Text
    }
}

/// Số dòng của từng lần một giá trị xuất hiện trong file.
pub struct Lines<'a> {
    text: &'a str,
    /// Nơi tìm tiếp của mỗi giá trị, để hai chỗ cùng giá trị không cùng chỉ một dòng.
    after: HashMap<String, usize>,
}

impl<'a> Lines<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            after: HashMap::new(),
        }
    }

    /// `None` khi file viết giá trị theo cách khác, như có ký tự thoát.
    pub fn of(&mut self, value: &str) -> Option<usize> {
        let first = value.lines().next()?;
        let after = self.after.entry(first.to_owned()).or_default();
        let at = *after + self.text.get(*after..)?.find(first)?;
        *after = at + first.len();
        Some(self.text[..at].matches('\n').count() + 1)
    }
}
