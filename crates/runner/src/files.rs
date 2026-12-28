use std::{io, path::PathBuf};

use base64::{
    Engine, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};

/// Which files requests may read.
#[derive(Clone, Debug)]
pub struct FileAccess {
    /// Relative paths start from this directory.
    pub root: PathBuf,
    /// Also allows files outside `root`. Off by default, since someone else's collection could send
    /// your private files.
    pub allow_outside: bool,
    /// Files readable even outside `root`. Relative paths also start from `root`.
    pub also: Vec<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("could not open file {path}: {}", reason(source))]
    Unreadable { path: String, source: io::Error },
    #[error(
        "file {path} is outside the working directory {}. Change it with --working-dir, or allow any file with --allow-outside-files",
        root.display()
    )]
    Outside { path: String, root: PathBuf },
    #[error("{0} is a directory, not a file")]
    Directory(String),
}

fn reason(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "no such file".to_owned(),
        io::ErrorKind::PermissionDenied => "permission denied".to_owned(),
        _ => error.to_string(),
    }
}

impl FileAccess {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            allow_outside: false,
            also: vec![],
        }
    }

    /// The real path of the file, after checking it may be read.
    pub fn resolve(&self, path: &str) -> Result<PathBuf, FileError> {
        let unreadable = |source| FileError::Unreadable {
            path: path.to_owned(),
            source,
        };
        // The canonical path keeps symlinks and ".." from escaping.
        let real = self.root.join(path).canonicalize().map_err(unreadable)?;
        if !self.allow_outside {
            let root = self.root.canonicalize().map_err(unreadable)?;
            let is_allowed =
                |file: &PathBuf| root.join(file).canonicalize().is_ok_and(|f| f == real);
            if !real.starts_with(&root) && !self.also.iter().any(is_allowed) {
                return Err(FileError::Outside {
                    path: path.to_owned(),
                    root,
                });
            }
        }
        if real.is_dir() {
            return Err(FileError::Directory(path.to_owned()));
        }
        Ok(real)
    }
}

/// Lenient like Node: ignores whitespace, accepts the URL alphabet and needs no `=`.
/// `None` for a character outside base64.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    const LENIENT: GeneralPurposeConfig = GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let text: String = text
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .map(|letter| match letter {
            '-' => '+',
            '_' => '/',
            letter => letter,
        })
        .collect();
    GeneralPurpose::new(&alphabet::STANDARD, LENIENT)
        .decode(text.trim_end_matches('='))
        .ok()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn workspace() -> (tempfile::TempDir, FileAccess) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("in/sub")).unwrap();
        fs::write(dir.path().join("in/a.txt"), "a").unwrap();
        fs::write(dir.path().join("secret"), "s").unwrap();
        let access = FileAccess::new(dir.path().join("in"));
        (dir, access)
    }

    #[test]
    fn reads_inside_the_root() {
        let (_dir, access) = workspace();
        assert!(access.resolve("a.txt").unwrap().ends_with("in/a.txt"));
        assert!(access.resolve("sub/../a.txt").is_ok());
    }

    #[test]
    fn refuses_every_way_out_of_the_root() {
        let (dir, access) = workspace();
        std::os::unix::fs::symlink(dir.path().join("secret"), dir.path().join("in/link")).unwrap();
        let absolute = dir.path().join("secret").display().to_string();
        for path in ["../secret", "link", &absolute] {
            let error = access.resolve(path).unwrap_err();
            assert!(
                matches!(error, FileError::Outside { .. }),
                "{path}: {error}"
            );
        }
    }

    #[test]
    fn allows_outside_when_asked() {
        let (_dir, mut access) = workspace();
        access.allow_outside = true;
        assert!(access.resolve("../secret").is_ok());

        let (_dir, mut access) = workspace();
        access.also = vec!["../secret".into()];
        assert!(access.resolve("sub/../../secret").is_ok());
        assert!(access.resolve("../in/../..").is_err());
    }

    #[test]
    fn explains_what_is_wrong() {
        let (_dir, access) = workspace();
        let missing = access.resolve("không-có.txt").unwrap_err().to_string();
        assert_eq!(missing, "could not open file không-có.txt: no such file");
        assert!(matches!(
            access.resolve("sub"),
            Err(FileError::Directory(_))
        ));
    }

    #[test]
    fn reads_loose_base64() {
        for text in [
            "Q09OVEVOVA==",
            "Q09OVEVOVA",
            "Q09O\nVEVO\r\n VA=",
            "Q09OVEVOVB",
        ] {
            assert_eq!(decode_base64(text).unwrap(), b"CONTENT", "{text}");
        }
        assert_eq!(decode_base64("-_-_"), decode_base64("+/+/"));
        assert_eq!(decode_base64("xin chào"), None);
    }
}
