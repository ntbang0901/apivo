//! Write workspace data to files for other apps to read, or as a backup.
//!
//! The caller has decided which values are written: secret variables not allowed into files already had their values
//! removed before they get here.

mod environments;
mod http;
mod names;
mod native;
mod note;
mod postman;
#[cfg(test)]
mod testing;
mod zip;

use s1post_store::{BodyDoc, BodyKind, Doc, EnvironmentDoc, PartKind, Tree};

use crate::{Chosen, OptionSpec};

pub use names::file_stem;
pub use note::OmissionNote;
pub use zip::archive;

/// What the user chose to export.
#[derive(Clone, Debug, Default)]
pub struct Export {
    /// Workspace name, given to files belonging to no particular item.
    pub workspace: String,
    pub collections: Vec<Tree>,
    pub environments: Vec<Environment>,
    pub globals: Option<EnvironmentDoc>,
}

#[derive(Clone, Debug)]
pub struct Environment {
    pub id: String,
    pub doc: EnvironmentDoc,
    /// `false` when included only because a chosen environment takes variables from it.
    pub chosen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutFile {
    /// Relative path, separated by `/`.
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Something the target format cannot hold, or holds differently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Omission {
    /// ID of the item.
    pub item: String,
    pub note: OmissionNote,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub files: Vec<OutFile>,
    pub omissions: Vec<Omission>,
}

/// A writable format.
pub trait Writer: Send + Sync {
    /// Stable short name, such as `postman`.
    fn id(&self) -> &'static str;

    fn options(&self) -> &'static [OptionSpec] {
        &[]
    }

    /// This format is always a ZIP of several files.
    fn is_archive(&self) -> bool {
        false
    }

    /// Whether the field at `pointer` of this item goes into the file, to avoid warning about what stays on this machine.
    fn holds(&self, _doc: &Doc, _pointer: &str) -> bool {
        true
    }

    /// The error is a message for the user.
    fn write(&self, export: &Export, options: &Chosen) -> Result<Output, String>;
}

/// The first is the default.
pub fn writers() -> &'static [&'static dyn Writer] {
    &[
        &postman::Collections,
        &postman::DataDump,
        &native::Native,
        &http::Http,
    ]
}

/// Paths of the files on this machine that bodies will send.
fn attached(body: &BodyDoc) -> Vec<&str> {
    let mut paths = vec![];
    match body.kind {
        BodyKind::File if !body.file.is_empty() => paths.push(body.file.as_str()),
        BodyKind::Multipart => {
            let files = body.parts.iter().filter(|part| part.kind == PartKind::File);
            for path in files.flat_map(|part| &part.files) {
                if !paths.contains(&path.as_str()) {
                    paths.push(path);
                }
            }
        }
        _ => {}
    }
    paths
}
