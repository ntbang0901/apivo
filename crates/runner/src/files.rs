use std::{
    io,
    path::{Path, PathBuf},
};

/// Request được đọc những file nào.
#[derive(Clone, Debug)]
pub struct FileAccess {
    /// Đường dẫn tương đối tính từ thư mục này.
    pub root: PathBuf,
    /// Cho đọc cả file nằm ngoài `root`. Tắt theo mặc định, vì collection của người khác có thể gửi
    /// file riêng của bạn đi.
    pub allow_outside: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("không mở được file {path}: {}", reason(source))]
    Unreadable { path: String, source: io::Error },
    #[error("file {path} nằm ngoài thư mục làm việc {}", root.display())]
    Outside { path: String, root: PathBuf },
    #[error("{0} là thư mục, không phải file")]
    Directory(String),
}

fn reason(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "không có file này".to_owned(),
        io::ErrorKind::PermissionDenied => "không có quyền đọc".to_owned(),
        _ => error.to_string(),
    }
}

impl FileAccess {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            allow_outside: false,
        }
    }

    /// Đường dẫn thật của file, sau khi đã kiểm tra là được phép đọc.
    pub fn resolve(&self, path: &str) -> Result<PathBuf, FileError> {
        let unreadable = |source| FileError::Unreadable {
            path: path.to_owned(),
            source,
        };
        // Lấy đường dẫn thật để symlink và ".." không vượt được ra ngoài.
        let real = self.root.join(path).canonicalize().map_err(unreadable)?;
        if !self.allow_outside {
            let root = self.root.canonicalize().map_err(unreadable)?;
            if !real.starts_with(&root) {
                return Err(FileError::Outside {
                    path: path.to_owned(),
                    root,
                });
            }
        }
        if real.is_dir() {
            return Err(FileError::Directory(path.to_owned()));
        }
        Ok(real)
    }
}

/// Kiểu nội dung đoán theo đuôi file.
pub(crate) fn content_type(path: &Path) -> String {
    mime_guess::from_path(path)
        .first_or_octet_stream()
        .essence_str()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn workspace() -> (tempfile::TempDir, FileAccess) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("in/sub")).unwrap();
        fs::write(dir.path().join("in/a.txt"), "a").unwrap();
        fs::write(dir.path().join("secret"), "s").unwrap();
        let access = FileAccess::new(dir.path().join("in"));
        (dir, access)
    }

    #[test]
    fn reads_inside_the_root() {
        let (_dir, access) = workspace();
        assert!(access.resolve("a.txt").unwrap().ends_with("in/a.txt"));
        assert!(access.resolve("sub/../a.txt").is_ok());
    }

    #[test]
    fn refuses_every_way_out_of_the_root() {
        let (dir, access) = workspace();
        std::os::unix::fs::symlink(dir.path().join("secret"), dir.path().join("in/link")).unwrap();
        let absolute = dir.path().join("secret").display().to_string();
        for path in ["../secret", "link", &absolute] {
            let error = access.resolve(path).unwrap_err();
            assert!(
                matches!(error, FileError::Outside { .. }),
                "{path}: {error}"
            );
        }
    }

    #[test]
    fn allows_outside_when_asked() {
        let (_dir, mut access) = workspace();
        access.allow_outside = true;
        assert!(access.resolve("../secret").is_ok());
    }

    #[test]
    fn explains_what_is_wrong() {
        let (_dir, access) = workspace();
        let missing = access.resolve("không-có.txt").unwrap_err().to_string();
        assert_eq!(
            missing,
            "không mở được file không-có.txt: không có file này"
        );
        assert!(matches!(
            access.resolve("sub"),
            Err(FileError::Directory(_))
        ));
    }

    #[test]
    fn guesses_content_type_by_extension() {
        for (name, expected) in [
            ("a.json", "application/json"),
            ("a.txt", "text/plain"),
            ("ảnh đẹp.PNG", "image/png"),
            ("noext", "application/octet-stream"),
        ] {
            assert_eq!(content_type(Path::new(name)), expected, "{name}");
        }
    }
}
