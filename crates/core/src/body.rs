use std::{io, path::PathBuf};

use bytes::Bytes;

/// One part of a body. A file is kept as a path so large files are sent without loading them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Bytes(Bytes),
    File { path: PathBuf, len: u64 },
}

/// A request body made of consecutive parts. It can be sent more than once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Body {
    parts: Vec<Part>,
}

impl Body {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn push_bytes(&mut self, bytes: impl Into<Bytes>) {
        let bytes = bytes.into();
        if !bytes.is_empty() {
            self.parts.push(Part::Bytes(bytes));
        }
    }

    /// The length is fixed here because `Content-Length` must be known before sending.
    pub fn push_file(&mut self, path: impl Into<PathBuf>) -> io::Result<()> {
        let path = path.into();
        let meta = std::fs::metadata(&path)?;
        if !meta.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} is not a file", path.display()),
            ));
        }
        self.parts.push(Part::File {
            path,
            len: meta.len(),
        });
        Ok(())
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn len(&self) -> u64 {
        self.parts
            .iter()
            .map(|part| match part {
                Part::Bytes(bytes) => bytes.len() as u64,
                Part::File { len, .. } => *len,
            })
            .sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads everything into memory, for signing schemes that hash the body.
    pub fn read_all(&self) -> io::Result<Bytes> {
        if let [Part::Bytes(only)] = self.parts.as_slice() {
            return Ok(only.clone());
        }
        let mut all = Vec::with_capacity(self.len() as usize);
        for part in &self.parts {
            match part {
                Part::Bytes(bytes) => all.extend_from_slice(bytes),
                Part::File { path, .. } => all.extend(std::fs::read(path)?),
            }
        }
        Ok(all.into())
    }
}

impl<T: Into<Bytes>> From<T> for Body {
    fn from(bytes: T) -> Self {
        let mut body = Self::empty();
        body.push_bytes(bytes);
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str, content: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("s1post-body-{}-{name}", std::process::id()));
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn joins_bytes_and_files_in_order() {
        let path = temp_file("join", b"FILE");
        let mut body = Body::from("start-");
        body.push_file(&path).unwrap();
        body.push_bytes("-end");
        assert_eq!(body.len(), 14);
        assert_eq!(body.read_all().unwrap(), "start-FILE-end");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn missing_file_and_directory_are_errors() {
        let mut body = Body::empty();
        assert!(body.push_file("/no/such/file").is_err());
        assert!(body.push_file(std::env::temp_dir()).is_err());
        assert!(body.is_empty());
    }

    #[test]
    fn empty_bytes_do_not_create_a_part() {
        assert!(Body::from("").parts().is_empty());
    }
}
