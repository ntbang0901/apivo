//! File dữ liệu của bộ test cũ, nằm trong thư mục `data/` của workspace.

use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

/// Ghi `text` vào `root/path` mà không đè file nào: tên đã có nội dung khác thì thêm số. Trả về đường
/// dẫn đã dùng, và chỗ của file nếu nó vừa được tạo.
pub(super) fn add(root: &Path, path: &str, text: &str) -> io::Result<(String, Option<PathBuf>)> {
    let mut parts = Path::new(path).components();
    if !parts.all(|part| matches!(part, Component::Normal(_))) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let (stem, extension) = path.rsplit_once('.').unwrap_or((path, "csv"));
    let numbered = (2..1000).map(|number| format!("{stem}-{number}.{extension}"));
    for name in std::iter::once(path.to_owned()).chain(numbered) {
        let place = root.join(&name);
        match fs::read(&place) {
            // Cùng nội dung thì là file của lần nhập trước, dùng lại.
            Ok(old) if old == text.as_bytes() => return Ok((name, None)),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                create(&place, text)?;
                return Ok((name, Some(place)));
            }
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn create(place: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = place.parent() {
        fs::create_dir_all(folder)?;
    }
    let written = fs::File::create_new(place)?.write_all(text.as_bytes());
    if written.is_err() {
        let _ = fs::remove_file(place);
    }
    written
}

/// Bỏ file đã tạo, trừ khi người dùng đã sửa nó.
pub(super) fn remove(place: &Path, text: &str) -> io::Result<()> {
    match fs::read(place) {
        Ok(now) if now == text.as_bytes() => {
            fs::remove_file(place)?;
            // Thư mục còn file khác thì lệnh này không làm gì.
            if let Some(folder) = place.parent() {
                let _ = fs::remove_dir(folder);
            }
            Ok(())
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}
