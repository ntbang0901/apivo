//! Compiles .proto files.

use std::collections::HashMap;

use protox::file::{File, FileResolver, GoogleFileResolver};

use super::{Problem, Schema, gather::Found, mistake::told};

/// Where the caller provides file content. Paths use `/` and are already joined from the import folder and file name.
pub trait Sources {
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

impl Schema {
    /// The files needed by `files`, themselves included: `(import name, path)`, sorted by name. Missing files
    /// are not in here, the rest is still complete.
    #[must_use]
    pub fn files_used(
        sources: &dyn Sources,
        files: &[String],
        import_paths: &[String],
    ) -> Vec<(String, String)> {
        let (found, _) = Found::gather(sources, files, import_paths);
        let mut used: Vec<_> = found.paths.into_iter().collect();
        used.sort();
        used
    }

    /// `files` and `import_paths` are paths as `sources` understands them; `""` is the root. Imports are searched in
    /// `import_paths`, then the folder of the importing file, then each parent folder.
    pub fn compile(
        sources: &dyn Sources,
        files: &[String],
        import_paths: &[String],
    ) -> Result<Self, Vec<Problem>> {
        let (found, problems) = Found::gather(sources, files, import_paths);
        if !problems.is_empty() {
            return Err(problems);
        }
        let names = found.roots;
        let mut compiler = protox::Compiler::with_file_resolver(Gathered(found.texts));
        compiler.include_source_info(true).include_imports(true);
        for name in &names {
            compiler
                .open_file(name)
                .map_err(|error| vec![problem(&error)])?;
        }
        Ok(Self {
            pool: compiler.descriptor_pool(),
            unusable: vec![],
        })
    }
}

/// Compiler errors are written `name:line:column: message`.
pub(super) fn problem(error: &protox::Error) -> Problem {
    // Only the `Debug` form carries the position.
    let text = format!("{error:?}");
    let mut parts = text.splitn(4, ':');
    let (file, line, column, rest) = (parts.next(), parts.next(), parts.next(), parts.next());
    let number = |part: Option<&str>| part.and_then(|part| part.trim().parse().ok());
    match (number(line), number(column), rest) {
        (Some(line), Some(column), Some(rest)) => Problem {
            file: file.unwrap_or_default().to_owned(),
            line: Some(line),
            column: Some(column),
            text: told(rest.trim()),
            missing: None,
        },
        _ => Problem::about(error.file().unwrap_or_default(), told(&error.to_string())),
    }
}

struct Gathered(HashMap<String, String>);

impl FileResolver for Gathered {
    fn open_file(&self, name: &str) -> Result<File, protox::Error> {
        match self.0.get(name) {
            Some(text) => File::from_source(name, text),
            None => GoogleFileResolver::new().open_file(name),
        }
    }
}
