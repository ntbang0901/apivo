//! A group of files picked together, and how a format reads the files next to its source.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::{Path, PathBuf},
};

use apivo_exchange::Beside;
use tempfile::TempDir;

use super::{Stop, page::Page};

/// A file larger than this inside a folder is rarely something the user meant to import.
const BIG: u64 = 64 * 1024 * 1024;
/// A file the user picked directly may be larger, as long as it still fits in memory.
pub const TOO_BIG: u64 = 512 * 1024 * 1024;
const MOST_FILES: usize = 50_000;
const SKIPPED_DIRS: [&str; 4] = [".git", "node_modules", "target", "dist"];
/// The only hidden folder that is read: Postman's YAML collections keep descriptions and examples
/// there.
const RESOURCES: &str = ".resources";

/// File contents by path.
pub type Files = BTreeMap<String, Vec<u8>>;

pub struct FileSet {
    place: Place,
    /// Paths of the files that can become a row in the import list.
    pub picked: Vec<String>,
    /// The user named each file, so an unreadable one has to be reported too.
    pub is_exact: bool,
    /// Folder or archive name, shown before the file name.
    pub label: String,
    pub skipped: Vec<String>,
    /// A temporary copy of a repository, removed once nobody needs it.
    keep: Option<TempDir>,
}

enum Place {
    Disk(PathBuf),
    Memory(Files),
    Web(Box<Page>),
}

impl FileSet {
    /// A few files that all live in `root`.
    pub fn exact(root: PathBuf, names: Vec<String>) -> Self {
        Self {
            place: Place::Disk(root),
            picked: names,
            is_exact: true,
            label: String::new(),
            skipped: vec![],
            keep: None,
        }
    }

    pub fn folder(root: PathBuf, stop: &Stop) -> io::Result<Self> {
        let walk = walk(&root, stop)?;
        Ok(Self {
            label: name_of(&root),
            place: Place::Disk(root),
            picked: walk.files,
            is_exact: false,
            skipped: walk.skipped,
            keep: None,
        })
    }

    pub fn clone_of(label: String, dir: TempDir, inside: &str, stop: &Stop) -> io::Result<Self> {
        let root = dir.path().join(inside);
        let set = match (root.parent(), root.file_name()) {
            // The address points straight at a file in the repository.
            (Some(parent), Some(name)) if root.is_file() => {
                Self::exact(parent.to_owned(), vec![name.to_string_lossy().into_owned()])
            }
            _ => Self::folder(root, stop)?,
        };
        Ok(Self {
            label,
            keep: Some(dir),
            ..set
        })
    }

    pub fn memory(label: String, files: Files, is_exact: bool) -> Self {
        let picked = files
            .keys()
            .filter(|path| is_exact || !is_ignored(path))
            .cloned()
            .collect();
        Self {
            place: Place::Memory(files),
            picked,
            is_exact,
            label,
            skipped: vec![],
            keep: None,
        }
    }

    /// One file from a web address.
    pub fn page(page: Page) -> Self {
        Self {
            picked: vec![page.name().to_owned()],
            place: Place::Web(Box::new(page)),
            is_exact: true,
            label: String::new(),
            skipped: vec![],
            keep: None,
        }
    }

    /// A web page came back, although the user gave the address of a file.
    pub fn web_page(&self) -> Option<&[u8]> {
        let Place::Web(page) = &self.place else {
            return None;
        };
        let name = page.name().to_lowercase();
        let start = String::from_utf8_lossy(&page.bytes()[..page.bytes().len().min(256)])
            .trim_start()
            .to_lowercase();
        let is_page = !name.ends_with(".html")
            && !name.ends_with(".htm")
            && (start.starts_with("<!doctype html") || start.starts_with("<html"));
        is_page.then(|| page.bytes())
    }

    /// Real path on disk, so the file can be watched. Temporary copies have none.
    pub fn disk_path(&self, path: &str) -> Option<PathBuf> {
        match &self.place {
            Place::Disk(root) if self.keep.is_none() => Some(root.join(path)),
            _ => None,
        }
    }

    /// Whether [`Self::source_of`] left an account or token out of a web address.
    pub fn drops_a_secret(&self) -> bool {
        matches!(&self.place, Place::Web(page) if page.drops_a_secret())
    }

    /// Where the file can be read from again: its web address or its path. `None` for dropped or
    /// pasted content and for temporary copies.
    pub fn source_of(&self, path: &str) -> Option<String> {
        match &self.place {
            Place::Web(page) => Some(page.saved_address()),
            _ => self
                .disk_path(path)
                .map(|path| path.to_string_lossy().into_owned()),
        }
    }

    /// Where this very content came from, account and token included, to read it again right away.
    /// Never to be written down.
    pub fn address_of(&self, path: &str) -> Option<String> {
        match &self.place {
            Place::Web(page) => Some(page.full_address().to_owned()),
            _ => self.source_of(path),
        }
    }

    /// Name of the folder holding the file, empty when unknown.
    pub fn folder_of(&self, path: &str) -> String {
        match (path.rsplit_once('/'), &self.place) {
            (Some((dir, _)), _) => dir.rsplit('/').next().unwrap_or_default().to_owned(),
            (None, Place::Disk(root)) => name_of(root),
            (None, Place::Memory(_) | Place::Web(_)) => self.label.clone(),
        }
    }

    pub fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        match &self.place {
            Place::Web(page) => Ok(page.bytes().to_vec()),
            Place::Memory(files) => {
                let missing = || {
                    // For a single dropped file or pasted text the app does not know which folder
                    // it is in.
                    let hint = match self.is_exact {
                        true => ". Drop the whole folder that contains it so it can be read",
                        false => "",
                    };
                    let message = format!("no file {path}{hint}");
                    io::Error::new(io::ErrorKind::NotFound, message)
                };
                files.get(path).cloned().ok_or_else(missing)
            }
            Place::Disk(root) => {
                let full = root.join(path);
                // A symlink can lead outside what the user picked.
                if !fs::canonicalize(&full)?.starts_with(fs::canonicalize(root)?) {
                    return Err(outside(path));
                }
                read_up_to(&full, if self.is_exact { TOO_BIG } else { BIG })
            }
        }
    }

    /// Every file under the `base` subfolder, with paths relative to `base`.
    fn list(&self, base: &str) -> Vec<String> {
        match &self.place {
            Place::Web(_) => vec![],
            Place::Memory(files) => files
                .keys()
                .filter_map(|path| match base {
                    "" => Some(path.clone()),
                    _ => Some(path.strip_prefix(base)?.strip_prefix('/')?.to_owned()),
                })
                .collect(),
            Place::Disk(root) => walk(&root.join(base), &Stop::default())
                .map(|walk| walk.files)
                .unwrap_or_default(),
        }
    }
}

/// Check the size first, so a huge file does not fill memory before being refused.
pub fn read_up_to(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    if fs::metadata(path)?.len() > limit {
        let message = format!("the file is larger than {} MB", limit / 1024 / 1024);
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, message));
    }
    fs::read(path)
}

/// What one import may take from files it has already read. Each request that names the same large
/// file gets its own copy, so a few kilobytes of text could otherwise fill the memory.
pub struct Copies {
    /// Size of each file read so far.
    sizes: RefCell<HashMap<String, u64>>,
    left: Cell<u64>,
}

impl Default for Copies {
    fn default() -> Self {
        Self::up_to(128 * 1024 * 1024)
    }
}

impl Copies {
    fn up_to(left: u64) -> Self {
        Self {
            sizes: RefCell::default(),
            left: Cell::new(left),
        }
    }

    fn read(&self, path: &str, read: impl FnOnce() -> io::Result<Vec<u8>>) -> io::Result<Vec<u8>> {
        if let Some(size) = self.sizes.borrow().get(path) {
            let left = self.left.get().checked_sub(*size).ok_or_else(|| {
                let message = format!("{path} is used too many times to copy it each time");
                io::Error::new(io::ErrorKind::QuotaExceeded, message)
            })?;
            self.left.set(left);
        }
        let bytes = read()?;
        let size = bytes.len() as u64;
        self.sizes.borrow_mut().insert(path.to_owned(), size);
        Ok(bytes)
    }
}

/// The files next to a source, remembering which of them were read.
pub struct Near<'a> {
    set: &'a FileSet,
    base: String,
    address: Option<String>,
    environment_variables: &'a BTreeSet<String>,
    copies: &'a Copies,
    used: RefCell<BTreeSet<String>>,
}

impl<'a> Near<'a> {
    pub fn new(
        set: &'a FileSet,
        path: &str,
        environment_variables: &'a BTreeSet<String>,
        copies: &'a Copies,
    ) -> Self {
        Self {
            set,
            base: base_of(path).to_owned(),
            address: match &set.place {
                Place::Web(page) => Some(page.address()),
                _ => None,
            },
            environment_variables,
            copies,
            used: RefCell::default(),
        }
    }

    pub fn used(self) -> BTreeSet<String> {
        self.used.into_inner()
    }
}

/// The folder of a source. `X/.resources/definition.yaml` describes the whole folder `X`.
pub fn base_of(path: &str) -> &str {
    let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    match dir.strip_suffix(RESOURCES) {
        Some(parent) => parent.trim_end_matches('/'),
        None => dir,
    }
}

impl Beside for Near<'_> {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        if let Place::Web(page) = &self.set.place {
            return self.copies.read(reference, || page.open(reference));
        }
        let path = resolve(&self.base, reference)?;
        let bytes = self.copies.read(&path, || self.set.read(&path))?;
        self.used.borrow_mut().insert(path);
        Ok(bytes)
    }

    /// Not marked as used: a `.env` file can still be imported as an environment as before.
    fn dotenv(&self) -> io::Result<Vec<u8>> {
        match (&self.set.place, self.base.as_str()) {
            (Place::Web(_), _) => Err(io::ErrorKind::NotFound.into()),
            (_, "") => self.set.read(".env"),
            (_, base) => self.set.read(&format!("{base}/.env")),
        }
    }

    fn list(&self) -> Vec<String> {
        self.set.list(&self.base)
    }

    fn environment_variables(&self) -> Vec<String> {
        self.environment_variables.iter().cloned().collect()
    }

    fn address(&self) -> Option<&str> {
        self.address.as_deref()
    }
}

fn resolve(base: &str, reference: &str) -> io::Result<String> {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    if reference.starts_with('/') || reference.contains(':') {
        return Err(outside(reference));
    }
    for part in reference.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop().ok_or_else(|| {
                    let hint = "Pick the folder that holds both so it can be read";
                    let message = format!("{reference} is outside the folder you picked. {hint}");
                    io::Error::new(io::ErrorKind::PermissionDenied, message)
                })?;
            }
            // A stranger's document must not pull hidden files, such as `.env`, into the workspace.
            part if part.starts_with('.') && part != RESOURCES => return Err(outside(reference)),
            part => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

fn outside(path: &str) -> io::Error {
    let message = format!("{path} is outside what you picked");
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

struct Walk {
    files: Vec<String>,
    skipped: Vec<String>,
}

fn walk(root: &Path, stop: &Stop) -> io::Result<Walk> {
    walk_up_to(root, stop, MOST_FILES)
}

fn walk_up_to(root: &Path, stop: &Stop, most: usize) -> io::Result<Walk> {
    let mut walk = Walk {
        files: vec![],
        skipped: vec![],
    };
    let mut waiting = vec![(root.to_owned(), String::new())];
    while let Some((dir, prefix)) = waiting.pop() {
        if stop.is_stopped() {
            break;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            // A subfolder that may not be read still leaves the rest readable.
            Err(_) if !prefix.is_empty() => {
                walk.skipped.push(prefix);
                continue;
            }
            Err(error) => return Err(error),
        };
        for entry in entries {
            if walk.files.len() >= most {
                let message = format!(
                    "there are more than {most} files here; pick a smaller \
                    folder"
                );
                return Err(io::Error::other(message));
            }
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if !is_ignored_dir(&name) {
                    waiting.push((entry.path(), path));
                }
            } else if kind.is_file() && !is_ignored(&name) {
                if entry.metadata()?.len() > BIG {
                    walk.skipped.push(path);
                } else {
                    walk.files.push(path);
                }
            }
        }
    }
    walk.files.sort();
    Ok(walk)
}

fn is_ignored_dir(name: &str) -> bool {
    SKIPPED_DIRS.contains(&name) || (name.starts_with('.') && name != RESOURCES)
}

fn is_ignored(path: &str) -> bool {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let is_env = name == ".env" || name.starts_with(".env.");
    (name.starts_with('.') && !is_env)
        || dir
            .split('/')
            .any(|part| is_ignored_dir(part) || part == "__MACOSX")
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_cannot_leave_the_chosen_folder() {
        assert_eq!(resolve("a/b", "../c/./d.yaml").unwrap(), "a/c/d.yaml");
        assert_eq!(resolve("", "x.yaml").unwrap(), "x.yaml");
        assert_eq!(
            resolve("a", ".resources/x.yaml").unwrap(),
            "a/.resources/x.yaml"
        );
        for bad in [
            "../../x",
            "/etc/passwd",
            "C:\\x",
            "..\\..\\x",
            ".env",
            "b/.ssh/id",
        ] {
            assert!(resolve("a", bad).is_err(), "{bad}");
        }
    }

    /// One request file, or many of them, can name the same large file over and over.
    #[test]
    fn a_large_file_is_not_copied_without_end() {
        let files = Files::from([("big.txt".into(), vec![b'x'; 100])]);
        let set = FileSet::memory(String::new(), files, false);
        let names = BTreeSet::new();
        let copies = Copies::up_to(250);
        let near = |path: &str| Near::new(&set, path, &names, &copies);
        let (one, other) = (near("a.http"), near("b.http"));
        assert!(one.read("big.txt").is_ok());
        assert!(one.read("./big.txt").is_ok());
        assert!(other.read("big.txt").is_ok());
        for near in [&one, &other] {
            let error = near.read("big.txt").unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::QuotaExceeded);
        }
    }

    #[test]
    fn a_definition_describes_the_folder_around_it() {
        assert_eq!(base_of("X/.resources/definition.yaml"), "X");
        assert_eq!(base_of(".resources/definition.yaml"), "");
        assert_eq!(base_of("X/collection.yaml"), "X");
        assert_eq!(base_of("a.json"), "");
    }

    #[cfg(unix)]
    #[test]
    fn folders_of_tools_and_links_are_not_followed() {
        let home = tempfile::tempdir().unwrap();
        let write = |path: &str| {
            let path = home.path().join("picked").join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        };
        for path in [
            "a.json",
            ".env",
            ".env.local",
            ".DS_Store",
            "node_modules/b.json",
            ".git/config",
            "X/.resources/definition.yaml",
            "dist/c.json",
            "sâu/target/d.json",
            "sâu/đ 😀.yaml",
        ] {
            write(path);
        }
        fs::write(home.path().join("ngoài.json"), "secret").unwrap();
        std::os::unix::fs::symlink(
            home.path().join("ngoài.json"),
            home.path().join("picked/link.json"),
        )
        .unwrap();
        let set = FileSet::folder(home.path().join("picked"), &Stop::default()).unwrap();
        assert_eq!(
            set.picked,
            [
                ".env",
                ".env.local",
                "X/.resources/definition.yaml",
                "a.json",
                "sâu/đ 😀.yaml"
            ]
        );
        assert!(set.read("link.json").is_err());
        assert!(set.read("a.json").is_ok());
    }

    #[test]
    fn a_folder_with_too_many_files_is_refused_instead_of_cut_short() {
        let home = tempfile::tempdir().unwrap();
        for name in ["a", "b", "c"] {
            fs::write(home.path().join(name), "x").unwrap();
        }
        let walk = |most| walk_up_to(home.path(), &Stop::default(), most);
        assert_eq!(walk(3).unwrap().files.len(), 3);
        assert!(walk(2).err().unwrap().to_string().contains("smaller"));
    }
}
