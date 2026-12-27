//! Đoạn chỉ dẫn cho coding agent trong `AGENTS.md` hay `CLAUDE.md`, nằm giữa hai dòng đánh dấu để
//! chạy lại không thêm lần hai.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use s1post_shared::workspace::real;

use crate::output::{self, Access};

const BEGIN: &str = "<!-- s1post:bắt đầu -->";
const END: &str = "<!-- s1post:kết thúc -->";

pub fn candidates(root: &Path) -> [PathBuf; 2] {
    [root.join("AGENTS.md"), root.join("CLAUDE.md")]
}

/// File đã có đoạn này, nếu không thì `CLAUDE.md` khi dự án chỉ có nó, còn lại là `AGENTS.md`.
pub fn file(root: &Path) -> PathBuf {
    let [agents, claude] = candidates(root);
    if has(&claude) || (!agents.exists() && claude.exists()) {
        claude
    } else {
        agents
    }
}

pub fn has(file: &Path) -> bool {
    fs::read_to_string(file).is_ok_and(|text| text.contains(BEGIN))
}

pub fn write(file: &Path, project: &Path, workspace: &Path) -> Result<()> {
    let old = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        // File không đọc được mà ghi đè thì mất nội dung của người dùng.
        Err(error) => return Err(error).with_context(|| file.display().to_string()),
    };
    let new = merged(&old, &section(&real(project), &real(workspace)));
    if new != old {
        output::save(file, Access::Shared, new.as_bytes())?;
    }
    Ok(())
}

fn merged(old: &str, section: &str) -> String {
    let span = old.find(BEGIN).and_then(|start| {
        let end = start + old[start..].find(END)? + END.len();
        Some((start, end))
    });
    match span {
        Some((start, end)) => {
            let rest = old[end..].strip_prefix('\n').unwrap_or(&old[end..]);
            format!("{}{section}{rest}", &old[..start])
        }
        None if old.is_empty() => section.to_owned(),
        None => format!("{}\n\n{section}", old.trim_end_matches('\n')),
    }
}

fn section(project: &Path, workspace: &Path) -> String {
    let place = workspace.strip_prefix(project).unwrap_or(workspace);
    let place = match place.as_os_str().is_empty() {
        true => "thư mục gốc của dự án".to_owned(),
        false => format!("`{}/`", place.display()),
    };
    format!(
        "{BEGIN}
## API của dự án

Request, environment và test API nằm trong {place} (workspace của s1post, file YAML). Dùng lệnh
`s1post` thay vì sửa file bằng tay.

- `s1post describe --json` liệt kê mọi lệnh. `s1post describe <chỗ>` tả một collection hay request.
- `s1post search <chữ> --json` tìm, `s1post request update <chỗ> …` sửa.
- `s1post send <chỗ> -e <environment>` gửi một request đã lưu, `s1post run <collection>` chạy test.
- Sửa xong chạy `s1post lint`, trước khi commit chạy `s1post scan`.
- Không ghi mật khẩu hay token vào file. Dùng `s1post env set <environment> <biến> --secret`.
{END}
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_is_added_once_and_leaves_the_rest_alone() {
        let section = format!("{BEGIN}\nmới\n{END}\n");
        let added = merged("# Dự án\n", &section);
        assert_eq!(added, format!("# Dự án\n\n{section}"));
        assert_eq!(merged(&added, &section), added);
        let old = format!("a\n{BEGIN}\ncũ\n{END}\nb\n");
        assert_eq!(merged(&old, &section), format!("a\n{section}b\n"));
        assert_eq!(merged("", &section), section);
    }
}
