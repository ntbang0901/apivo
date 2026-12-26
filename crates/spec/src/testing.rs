//! Đồ dùng chung cho test của crate này.

use std::{collections::BTreeMap, io};

use s1post_exchange::Beside;

/// Các file nằm cạnh nhau trong bộ nhớ.
#[derive(Default)]
pub struct Folder {
    files: BTreeMap<String, String>,
    pub address: Option<String>,
}

impl Folder {
    pub fn new(files: &[(&'static str, &str)]) -> Self {
        let files = files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()));
        Self {
            files: files.collect(),
            address: None,
        }
    }

    pub fn bytes(&self, path: &str) -> &[u8] {
        self.files[path].as_bytes()
    }
}

impl Beside for Folder {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let text = self.files.get(reference).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("không có file {reference}"),
            )
        })?;
        Ok(text.clone().into_bytes())
    }

    fn address(&self) -> Option<&str> {
        self.address.as_deref()
    }
}
