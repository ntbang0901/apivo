//! Runs right away what is not yet a workspace mock: a `.js` file, a Postman mock folder, or an s1post mock
//! folder lying outside. It is copied into a temporary workspace removed when the command ends.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use s1post_exchange::{PostmanMock, postman_mocks};
use s1post_mock::{add_postman, new_code_mock, running, write_made};
use s1post_store::{Doc, Place, Workspace};

use crate::workspace;

enum Kind {
    Script,
    Postman,
    Folder,
}

pub struct Loose {
    kind: Kind,
    from: PathBuf,
    /// Temporary workspace.
    root: PathBuf,
    mock: Option<String>,
}

impl Drop for Loose {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// An s1post mock folder already listed among the mocks of a workspace.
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

/// `None` when `path` is not something that can run this way.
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

/// The real folder, not a link: a link could lead outside the mock folder.
fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// Copies over `to`, keeping files only `to` has.
pub(super) fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        // Skip symlinks, or code could read things outside the mock folder.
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
            "this folder holds several mocks ({}); give the folder of one of them",
            names.join(", ")
        );
    }
    found.pop().context("this folder has no mock")
}

impl Loose {
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The places to watch, to restart when the user edits.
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

    /// Copies the latest version into the temporary workspace. Returns the ID of the mock there.
    pub fn load(&mut self) -> Result<String> {
        if !Workspace::is_workspace(&self.root) {
            Workspace::create(&self.root, "Temporary mock")?;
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
            .context("cannot read the folder name")?;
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
        id.with_context(|| format!("{}: cannot read mock.yaml", self.from.display()))
    }

    fn load_script(&self) -> Result<String> {
        let code = fs::read_to_string(&self.from)
            .with_context(|| format!("cannot read {}", self.from.display()))?;
        let mut space = Workspace::open(&self.root)?;
        let name = self.from.file_stem().unwrap_or_default().to_string_lossy();
        let mut doc = new_code_mock(&space, &name, None);
        write_made(&mut doc, &code, None);
        let beside = self.from.parent().unwrap_or(&self.from);
        let id = self.put(&mut space, Doc::Mock(Box::new(doc)))?;
        let home = space.get(&id)?.path.parent().map(Path::to_owned);
        let home = home.context("the mock has no folder")?;
        for name in ["lib", "data"] {
            let (from, to) = (beside.join(name), home.join(name));
            if to.exists() {
                fs::remove_dir_all(&to)?;
            }
            if is_folder(&from) {
                copy_folder(&from, &to)?;
            }
        }
        Ok(id)
    }

    fn load_postman(&self) -> Result<String> {
        let found = one_postman(&self.from)?;
        let mut space = Workspace::open(&self.root)?;
        let Some(id) = &self.mock else {
            let (id, warnings) = add_postman(&mut space, found)?;
            for warning in warnings {
                eprintln!("Note: {warning}");
            }
            return Ok(id);
        };
        space.save(id, Doc::Mock(Box::new(found.doc)), None)?;
        let home = space.get(id)?.path.parent().map(Path::to_owned);
        let home = home.context("the mock has no folder")?;
        for (file, bytes) in found.files {
            let target = home.join(file);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(target, bytes)?;
        }
        Ok(id.clone())
    }

    /// Writes to the previous place, so the mock ID stays the same for the whole run.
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
