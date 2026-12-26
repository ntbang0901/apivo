use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;

use crate::{ApiError, domain::workspace::real};

/// `path` có nằm trong `folder` không, kể cả khi file chưa có hoặc đi qua symlink.
pub(super) fn is_inside(path: &Path, folder: &Path) -> bool {
    let there = path.ancestors().find(|one| one.exists());
    there.is_some_and(|one| real(one).starts_with(real(folder)))
}

/// Ghi mọi file, hoặc không file nào. Có file đang tồn tại mà chưa được đồng ý thay thì trả về tên
/// của chúng và không ghi gì.
pub(super) fn save(
    targets: &[(PathBuf, Vec<u8>)],
    overwrite: bool,
    private: bool,
) -> Result<Vec<String>, ApiError> {
    if !overwrite {
        let name = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let taken = targets.iter().filter(|(path, _)| path.exists());
        let clashes: Vec<String> = taken.map(|(path, _)| name(path)).collect();
        if !clashes.is_empty() {
            return Ok(clashes);
        }
    }
    // Ghi hết vào file tạm rồi mới đổi tên, để hỏng giữa chừng không làm mất file cũ.
    let mut drafts = vec![];
    for (path, bytes) in targets {
        let failed = |error: io::Error| {
            ApiError::refused(format!("không ghi được {}: {error}", path.display()))
        };
        if path.is_dir() {
            return Err(ApiError::refused(format!(
                "{} là một thư mục, hãy chọn tên file",
                path.display()
            )));
        }
        let home = path.parent().filter(|home| !home.as_os_str().is_empty());
        let home = home.unwrap_or(Path::new("."));
        fs::create_dir_all(home).map_err(failed)?;
        let mut draft = NamedTempFile::new_in(home).map_err(failed)?;
        draft.write_all(bytes).map_err(failed)?;
        if !private {
            share(draft.as_file()).map_err(failed)?;
        }
        drafts.push((draft, path));
    }
    for (draft, path) in drafts {
        draft.persist(path).map_err(|error| {
            ApiError::refused(format!(
                "không ghi được {}: {}",
                path.display(),
                error.error
            ))
        })?;
    }
    Ok(vec![])
}

/// File tạm chỉ chủ máy đọc được, còn file xuất thường là để đưa cho người khác.
fn share(file: &fs::File) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o644))?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}
