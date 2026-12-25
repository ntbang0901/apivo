//! Đồ dùng chung cho test của các định dạng.

use std::{collections::BTreeMap, io};

use serde_json::Map;

use crate::{Beside, Bundle, Chosen, Format, Source, Unreadable, formats};

/// Các file nằm cạnh nhau trong bộ nhớ.
#[derive(Default)]
pub(crate) struct Files(BTreeMap<&'static str, &'static str>);

impl Files {
    pub fn new(files: &[(&'static str, &'static str)]) -> Self {
        Self(files.iter().copied().collect())
    }

    /// Đọc `path` như người dùng vừa chọn nó, với các file khác nằm bên cạnh.
    pub fn read(&self, name: &str, path: &str) -> Result<Bundle, Unreadable> {
        read_beside(name, self.0[path].as_bytes(), self)
    }
}

impl Beside for Files {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let text = self.0.get(reference).ok_or(io::ErrorKind::NotFound)?;
        Ok(text.as_bytes().to_vec())
    }

    fn list(&self) -> Vec<String> {
        self.0.keys().map(|path| (*path).to_owned()).collect()
    }
}

pub(crate) fn format_of(name: &str, bytes: &[u8]) -> Option<&'static str> {
    let source = Source { name, bytes };
    formats()
        .iter()
        .find(|format| format.recognizes(&source))
        .map(|format| format.id())
}

pub(crate) fn read_beside(
    name: &str,
    bytes: &[u8],
    beside: &dyn Beside,
) -> Result<Bundle, Unreadable> {
    let source = Source { name, bytes };
    let format: &dyn Format = *formats()
        .iter()
        .find(|format| format.recognizes(&source))
        .unwrap_or_else(|| panic!("không định dạng nào nhận {name:?}"));
    format.read(&source, &Chosen::new(format.options(), &Map::new()), beside)
}

pub(crate) fn read(name: &str, bytes: &[u8]) -> Result<Bundle, Unreadable> {
    read_beside(name, bytes, &crate::Alone)
}
