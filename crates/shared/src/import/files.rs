//! Một nhóm file được chọn cùng nhau, và cách một định dạng đọc các file nằm cạnh nguồn của nó.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use s1post_exchange::Beside;
use tempfile::TempDir;

use super::{Stop, page::Page};

/// File lớn hơn mức này trong một thư mục hầu như không phải thứ người dùng muốn nhập.
const BIG: u64 = 64 * 1024 * 1024;
/// File do chính người dùng chọn thì được lớn hơn, miễn là còn đọc nổi vào bộ nhớ.
pub const TOO_BIG: u64 = 512 * 1024 * 1024;
const MOST_FILES: usize = 50_000;
const SKIPPED_DIRS: [&str; 4] = [".git", "node_modules", "target", "dist"];
/// Thư mục ẩn duy nhất được đọc: collection YAML của Postman để mô tả và ví dụ ở đây.
const RESOURCES: &str = ".resources";

/// Nội dung các file theo đường dẫn.
pub type Files = BTreeMap<String, Vec<u8>>;

pub struct FileSet {
    place: Place,
    /// Đường dẫn các file có thể thành một dòng trong danh sách nhập.
    pub picked: Vec<String>,
    /// Người dùng chỉ đích danh từng file, nên file nào không đọc được cũng phải nói rõ.
    pub is_exact: bool,
    /// Tên thư mục hoặc file nén, đứng trước tên file khi hiện ra.
    pub label: String,
    pub skipped: Vec<String>,
    /// Bản chép tạm của một repo, tự xóa khi không ai cần nữa.
    keep: Option<TempDir>,
}

enum Place {
    Disk(PathBuf),
    Memory(Files),
    Web(Box<Page>),
}

impl FileSet {
    /// Vài file cùng nằm trong `root`.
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
            // Địa chỉ trỏ thẳng tới một file trong repo.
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

    /// Một file từ địa chỉ web.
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

    /// Nội dung của trang web mà địa chỉ trả về, trong khi người dùng đưa địa chỉ của một file.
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

    /// Đường dẫn thật trên đĩa, để theo dõi được file. Bản chép tạm thì không có.
    pub fn disk_path(&self, path: &str) -> Option<PathBuf> {
        match &self.place {
            Place::Disk(root) if self.keep.is_none() => Some(root.join(path)),
            _ => None,
        }
    }

    /// Tên thư mục chứa file, trống khi không biết.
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
                    // File kéo thả lẻ hay chữ dán thì app không biết thư mục của nó ở đâu.
                    let hint = match self.is_exact {
                        true => ". Kéo cả thư mục chứa nó vào thì app đọc được",
                        false => "",
                    };
                    let message = format!("không có file {path}{hint}");
                    io::Error::new(io::ErrorKind::NotFound, message)
                };
                files.get(path).cloned().ok_or_else(missing)
            }
            Place::Disk(root) => {
                let full = root.join(path);
                // Symlink có thể dẫn ra ngoài chỗ người dùng đã chọn.
                if !fs::canonicalize(&full)?.starts_with(fs::canonicalize(root)?) {
                    return Err(outside(path));
                }
                read_up_to(&full, if self.is_exact { TOO_BIG } else { BIG })
            }
        }
    }

    /// Mọi file nằm trong thư mục con `base`, đường dẫn tính từ `base`.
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

/// Xem cỡ trước, để một file khổng lồ không chiếm hết bộ nhớ rồi mới bị từ chối.
pub fn read_up_to(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    if fs::metadata(path)?.len() > limit {
        let message = format!("file lớn hơn {} MB", limit / 1024 / 1024);
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, message));
    }
    fs::read(path)
}

/// Các file nằm cạnh một nguồn, và nhớ lại những file nào đã được đọc.
pub struct Near<'a> {
    set: &'a FileSet,
    base: String,
    address: Option<String>,
    environment_variables: &'a BTreeSet<String>,
    used: RefCell<BTreeSet<String>>,
}

impl<'a> Near<'a> {
    pub fn new(set: &'a FileSet, path: &str, environment_variables: &'a BTreeSet<String>) -> Self {
        Self {
            set,
            base: base_of(path).to_owned(),
            address: match &set.place {
                Place::Web(page) => Some(page.address()),
                _ => None,
            },
            environment_variables,
            used: RefCell::default(),
        }
    }

    pub fn used(self) -> BTreeSet<String> {
        self.used.into_inner()
    }
}

/// Thư mục của một nguồn. `X/.resources/definition.yaml` mô tả cả thư mục `X`.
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
            return page.open(reference);
        }
        let path = resolve(&self.base, reference)?;
        let bytes = self.set.read(&path)?;
        self.used.borrow_mut().insert(path);
        Ok(bytes)
    }

    /// Không đánh dấu là đã dùng: file `.env` vẫn nhập được thành môi trường như trước.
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
                    let hint = "Chọn thư mục chứa cả hai thì app đọc được";
                    let message = format!("{reference} nằm ngoài thư mục đã chọn. {hint}");
                    io::Error::new(io::ErrorKind::PermissionDenied, message)
                })?;
            }
            // Tài liệu của người lạ không được kéo file ẩn, như `.env`, vào workspace.
            part if part.starts_with('.') && part != RESOURCES => return Err(outside(reference)),
            part => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

fn outside(path: &str) -> io::Error {
    let message = format!("{path} nằm ngoài chỗ đã chọn");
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
            // Thiếu quyền đọc một thư mục con thì vẫn đọc được phần còn lại.
            Err(_) if !prefix.is_empty() => {
                walk.skipped.push(prefix);
                continue;
            }
            Err(error) => return Err(error),
        };
        for entry in entries {
            if walk.files.len() >= most {
                let message = format!("ở đây có hơn {most} file; hãy chọn thư mục nhỏ hơn");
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
            let path = home.path().join("kho").join(path);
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
        fs::write(home.path().join("ngoài.json"), "mật").unwrap();
        std::os::unix::fs::symlink(
            home.path().join("ngoài.json"),
            home.path().join("kho/link.json"),
        )
        .unwrap();
        let set = FileSet::folder(home.path().join("kho"), &Stop::default()).unwrap();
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
        assert!(walk(2).err().unwrap().to_string().contains("nhỏ hơn"));
    }
}
