use std::io;

use crate::{Bundle, Chosen, OptionSpec};

/// What the user brought in: a file, or pasted text.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    /// File name, empty for pasted text.
    pub name: &'a str,
    pub bytes: &'a [u8],
}

impl<'a> Source<'a> {
    /// The head of the content, enough to guess the format without reading a whole large file.
    pub fn head(&self) -> std::borrow::Cow<'a, str> {
        let bytes = self
            .bytes
            .strip_prefix(b"\xef\xbb\xbf")
            .unwrap_or(self.bytes);
        String::from_utf8_lossy(&bytes[..bytes.len().min(HEAD)])
    }
}

const HEAD: usize = 4096;

/// Reads the companion files of a source, such as `$ref: ./common.yaml`, or a whole Bruno collection folder.
/// A file read through here is part of the source, so it does not show as its own row when importing.
pub trait Beside {
    /// `reference` is a relative path written in the source. Only what is within the scope the user picked
    /// can be read.
    fn read(&self, reference: &str) -> io::Result<Vec<u8>>;

    /// The `.env` file next to the source. Kept apart from `read` because a reference written in a stranger's document must
    /// not point at hidden files.
    fn dotenv(&self) -> io::Result<Vec<u8>> {
        self.read(".env")
    }

    /// Relative paths of every file in the source's folder or below, ordered by name.
    fn list(&self) -> Vec<String> {
        vec![]
    }

    /// Names of the environment variables that exist where this will be imported. Environments beat collections, so variables the
    /// import creates for secrets must not reuse these names.
    fn environment_variables(&self) -> Vec<String> {
        vec![]
    }

    /// The web address the source was downloaded from, to resolve relative addresses written inside.
    fn address(&self) -> Option<&str> {
        None
    }
}

/// A source on its own, such as pasted text.
pub struct Alone;

impl Beside for Alone {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let message = format!("companion file {reference} is missing");
        Err(io::Error::new(io::ErrorKind::NotFound, message))
    }
}

/// An importable format.
pub trait Format: Send + Sync {
    /// Stable short name, such as `openapi`.
    fn id(&self) -> &'static str;

    /// Display name, such as `OpenAPI`.
    fn name(&self) -> &'static str;

    fn options(&self) -> &'static [OptionSpec] {
        &[]
    }

    /// Quick guess whether the content is this format.
    fn recognizes(&self, source: &Source) -> bool;

    fn read(
        &self,
        source: &Source,
        options: &Chosen,
        beside: &dyn Beside,
    ) -> Result<Bundle, Unreadable>;
}

/// Content that cannot be read, with the reason for the user.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct Unreadable {
    pub message: String,
    /// Line and column counted from 1, when the spot is known.
    pub at: Option<(usize, usize)>,
}

impl Unreadable {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            at: None,
        }
    }
}
