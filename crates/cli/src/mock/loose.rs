//! Chạy ngay thứ chưa phải mock của workspace: một file `.js`, thư mục mock của Postman, hay thư mục
//! mock của s1post nằm ngoài. Chúng được chép vào một workspace tạm, xóa khi lệnh xong.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use s1post_exchange::{PostmanMock, postman_mocks};
use s1post_mock::{add_postman, new_code_mock, running, write_made};
use s1post_store::{Doc, MockHelper, Place, Workspace};

use crate::workspace;

enum Kind {
    Script,
    Postman,
    Folder,
}

pub struct Loose {
    kind: Kind,
    from: PathBuf,
    /// Workspace tạm.
    root: PathBuf,
    mock: Option<String>,
}

impl Drop for Loose {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Thư mục mock của s1post đã nằm trong danh sách mock của một workspace.
fn is_listed(dir: &Path) -> bool {
    let Some(root) = workspace::root_of(dir) else {
        return false;
    };
    let Ok(space) = Workspace::open(root) else {
        return false;
    };
    space.mocks().iter().any(|id| {
        let home = space.get(id).ok().and_then(|entry| entry.path.parent());
        home == Some(dir)
    })
}

fn has_postman_config(dir: &Path) -> bool {
    let here = dir.join("config.yaml").is_file();
    here || fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|entry| entry.path().join("config.yaml").is_file())
    })
}

/// `None` khi `path` không phải thứ chạy tạm được.
pub fn detect(path: &Path) -> Option<Loose> {
    let from = path.canonicalize().ok()?;
    let kind = if from.is_file() {
        match from.extension()?.to_str()? {
            "js" => Kind::Script,
            _ => return None,
        }
    } else if from.join("mock.yaml").is_file() {
        if is_listed(&from) {
            return None;
        }
        Kind::Folder
    } else if has_postman_config(&from) && workspace::root_of(&from) != Some(from.as_path()) {
        Kind::Postman
    } else {
        return None;
    };
    let root = env::temp_dir().join(format!("s1post-mock-{}", running::new_token()));
    Some(Loose {
        kind,
        from,
        root,
        mock: None,
    })
}

/// Thư mục thật, không phải lối tắt: lối tắt có thể dẫn ra ngoài thư mục mock.
fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        // Bỏ symlink, kẻo code đọc được thứ nằm ngoài thư mục mock.
        match entry.file_type()? {
            kind if kind.is_dir() => copy_folder(&entry.path(), &target)?,
            kind if kind.is_file() => {
                fs::copy(entry.path(), target)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn one_postman(dir: &Path) -> Result<PostmanMock> {
    let mut found = postman_mocks(dir).map_err(|error| anyhow::anyhow!(error.message))?;
    if found.len() > 1 {
        let names: Vec<&str> = found.iter().map(|one| one.doc.name.as_str()).collect();
        bail!(
            "thư mục này có nhiều mock ({}), hãy đưa thư mục của một mock",
            names.join(", ")
        );
    }
    found.pop().context("thư mục này không có mock nào")
}

impl Loose {
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Những chỗ cần theo dõi để chạy lại khi người dùng sửa.
    pub fn watched(&self) -> Vec<(PathBuf, bool)> {
        match self.kind {
            Kind::Script => {
                let beside = self.from.parent().unwrap_or(&self.from);
                let mut all = vec![(beside.to_owned(), false)];
                all.extend(
                    ["lib", "data"]
                        .map(|name| beside.join(name))
                        .into_iter()
                        .filter(|dir| dir.is_dir())
                        .map(|dir| (dir, true)),
                );
                all
            }
            Kind::Postman | Kind::Folder => vec![(self.from.clone(), true)],
        }
    }

    /// Chép bản mới nhất vào workspace tạm. Trả ID của mock trong đó.
    pub fn load(&mut self) -> Result<String> {
        if !Workspace::is_workspace(&self.root) {
            Workspace::create(&self.root, "Mock chạy thử")?;
        }
        let id = match self.kind {
            Kind::Folder => self.load_folder()?,
            Kind::Script => self.load_script()?,
            Kind::Postman => self.load_postman()?,
        };
        self.mock = Some(id.clone());
        Ok(id)
    }

    fn load_folder(&self) -> Result<String> {
        let name = self
            .from
            .file_name()
            .context("không đọc được tên thư mục")?;
        let mocks = self.root.join("mocks");
        let target = mocks.join(name);
        if target.exists() {
            fs::remove_dir_all(&target)?;
        }
        copy_folder(&self.from, &target)?;
        let shared = self.from.with_file_name("_lib");
        if is_folder(&shared) {
            copy_folder(&shared, &mocks.join("_lib"))?;
        }
        let space = Workspace::open(&self.root)?;
        let id = space.mocks().first().cloned();
        id.with_context(|| format!("{}: không đọc được mock.yaml", self.from.display()))
    }

    fn load_script(&self) -> Result<String> {
        let code = fs::read_to_string(&self.from)
            .with_context(|| format!("không đọc được {}", self.from.display()))?;
        let mut space = Workspace::open(&self.root)?;
        let name = self.from.file_stem().unwrap_or_default().to_string_lossy();
        let mut doc = new_code_mock(&space, &name, None);
        write_made(&mut doc, &code, None);
        let beside = self.from.parent().unwrap_or(&self.from);
        // `lib/` đi theo tài liệu mock, nên đọc thẳng vào đó.
        let helpers = fs::read_dir(beside.join("lib")).into_iter().flatten();
        doc.helpers = Some(
            helpers
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let path = entry.path();
                    let is_script = path.extension().is_some_and(|end| end == "js");
                    let name = path.file_stem()?.to_string_lossy().into_owned();
                    let code = fs::read_to_string(&path).ok()?;
                    is_script.then_some(MockHelper { name, code })
                })
                .collect(),
        );
        let id = self.put(&mut space, Doc::Mock(Box::new(doc)))?;
        let data = beside.join("data");
        if is_folder(&data) {
            let home = space.get(&id)?.path.parent().map(Path::to_owned);
            copy_folder(&data, &home.context("mock không có thư mục")?.join("data"))?;
        }
        Ok(id)
    }

    fn load_postman(&self) -> Result<String> {
        let found = one_postman(&self.from)?;
        let mut space = Workspace::open(&self.root)?;
        let Some(id) = &self.mock else {
            let (id, warnings) = add_postman(&mut space, found)?;
            for warning in warnings {
                eprintln!("Lưu ý: {warning}");
            }
            return Ok(id);
        };
        space.save(id, Doc::Mock(Box::new(found.doc)), None)?;
        let home = space.get(id)?.path.parent().map(Path::to_owned);
        let home = home.context("mock không có thư mục")?;
        for (file, bytes) in found.files {
            let target = home.join(file);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(target, bytes)?;
        }
        Ok(id.clone())
    }

    /// Ghi vào chỗ của lần trước, để ID của mock giữ nguyên suốt lần chạy.
    fn put(&self, space: &mut Workspace, doc: Doc) -> Result<String> {
        match &self.mock {
            Some(id) => {
                space.save(id, doc, None)?;
                Ok(id.clone())
            }
            None => Ok(space.add(doc, &Place::default())?),
        }
    }
}
