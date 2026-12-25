//! Nội dung đưa vào từ chữ trong lệnh, từ file hoặc từ lệnh đứng trước.

use super::Draft;
use crate::curl::{body::Piece, shell::Input};

impl Draft {
    /// Chữ, hoặc `@file`, hoặc `@-` là nội dung đưa vào từ ngoài.
    pub(super) fn data_or_file(
        &mut self,
        value: &str,
        input: Option<&Input>,
        tidy: impl Fn(String) -> String,
    ) -> Option<Piece> {
        match (value.strip_prefix('@'), input) {
            (None, _) => Some(Piece::Raw(value.to_owned())),
            (Some("-"), Some(Input::Text(text))) => Some(Piece::Raw(tidy(text.clone()))),
            (Some("-"), Some(Input::File(path))) => Some(self.file(path)),
            (Some("-"), None) => {
                self.notes
                    .push("body lấy từ kết quả của lệnh khác; hãy tự điền vào".into());
                None
            }
            (Some(path), _) => Some(self.file(path)),
        }
    }

    fn file(&mut self, path: &str) -> Piece {
        self.explain_path(path);
        Piece::File(path.to_owned())
    }

    pub(super) fn explain_path(&mut self, path: &str) {
        let is_absolute = path.starts_with('/') || path.get(1..3) == Some(":\\");
        if !is_absolute {
            self.notes.push(format!(
                "file {path} được tìm trong thư mục workspace; nếu nằm chỗ khác thì chọn lại"
            ));
        }
    }

    /// Giá trị của `--data-urlencode` và `--url-query`.
    pub(super) fn plain(&mut self, text: &str) -> Option<Piece> {
        let Some(at) = text.find(['=', '@']) else {
            return Some(Piece::Plain {
                name: None,
                value: text.to_owned(),
            });
        };
        let (name, rest) = text.split_at(at);
        if let Some(file) = rest.strip_prefix('@') {
            self.notes
                .push(format!("không đọc giá trị từ file {file}; hãy tự điền vào"));
            return (!name.is_empty()).then(|| Piece::Plain {
                name: Some(name.to_owned()),
                value: String::new(),
            });
        }
        Some(Piece::Plain {
            name: Some(name.to_owned()).filter(|name| !name.is_empty()),
            value: rest[1..].to_owned(),
        })
    }
}
