//! Content taken from text in the command, from a file or from the preceding command.

use super::Draft;
use crate::curl::{body::Piece, shell::Input};

impl Draft {
    /// Text, or `@file`, or `@-` for content fed in from outside.
    pub(super) fn data_or_file(
        &mut self,
        value: &str,
        input: Option<&Input>,
        tidy: impl Fn(String) -> String,
    ) -> Option<Piece> {
        match (value.strip_prefix('@'), input) {
            (None, _) => Some(Piece::Raw(value.to_owned())),
            (Some("-"), Some(Input::Text(text))) => Some(Piece::Raw(tidy(text.clone()))),
            (Some("-"), Some(Input::File(path))) => Some(Piece::File(path.clone())),
            (Some("-"), None) => {
                self.notes.push(
                    "the body comes from the output of another command; fill it in yourself".into(),
                );
                None
            }
            (Some(path), _) => Some(Piece::File(path.to_owned())),
        }
    }

    pub(super) fn explain_path(&mut self, path: &str) {
        let is_absolute = path.starts_with('/') || path.get(1..3) == Some(":\\");
        if !is_absolute {
            self.notes.push(format!(
                "file {path} is looked up in the workspace folder; if it is elsewhere, pick it again"
            ));
        }
    }

    /// The value of `--data-urlencode` and `--url-query`.
    pub(super) fn plain(&mut self, text: &str) -> Option<Piece> {
        let Some(at) = text.find(['=', '@']) else {
            return Some(Piece::Plain {
                name: None,
                value: text.to_owned(),
            });
        };
        let (name, rest) = text.split_at(at);
        if let Some(file) = rest.strip_prefix('@') {
            self.notes.push(format!(
                "the value from file {file} was not read; fill it in yourself"
            ));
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
