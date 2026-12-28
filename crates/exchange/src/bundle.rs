use s1post_store::{Doc, EnvironmentDoc, HeaderPreset, RequestDoc, Tree, VariableDoc};

/// Key in an environment's `extra` holding its old ID. Whoever places it into a workspace takes it out to reconnect the
/// references to the environment, then drops it.
pub const ENVIRONMENT_ID: &str = "id";

/// What was read from a source, not yet placed into any workspace.
///
/// A `secret` variable carries the real value in `value`. Whoever places it into a workspace must store that value in
/// the encrypted store, since workspace files must not contain it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bundle {
    pub collections: Vec<Tree>,
    /// A standalone request, for example from a cURL command.
    pub requests: Vec<RequestDoc>,
    /// A standalone non-HTTP item, for example a WebSocket file of s1post.
    pub others: Vec<Doc>,
    /// `extends` refers to another environment by name, or by its old ID.
    pub environments: Vec<EnvironmentDoc>,
    pub globals: Vec<VariableDoc>,
    pub header_presets: Vec<HeaderPreset>,
    pub notes: Vec<Note>,
    /// The position written in s1post's files, so files imported together keep their old order.
    pub order: Option<i64>,
    /// Number of notes not listed because there were too many.
    pub unlisted: usize,
    /// Companion files, such as data for running several iterations.
    pub files: Vec<DataFile>,
}

/// A file written into the workspace along with the collection that uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataFile {
    /// Path relative to the workspace folder, exactly as the collection's `RunConfig::data` records it.
    pub path: String,
    pub text: String,
}

/// What the user should know: what could not be converted, or is understood differently than in the old app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The place in the source, such as a request name. Empty means the whole source.
    pub place: String,
    pub text: String,
}

impl Bundle {
    pub fn note(&mut self, place: impl Into<String>, text: impl Into<String>) {
        self.notes.push(Note {
            place: place.into(),
            text: text.into(),
        });
    }
}
