//! An item exactly as written in its file, for syncing between machines.
//!
//! Does not go through `Doc`: a newer app writing one more default field must not make the whole
//! workspace look edited, and unknown keys have to travel to other machines.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value};

use super::{
    Change, Entry, GLOBALS, Place, Problem, StoreError, Workspace, disk,
    edit::{LAST, file_name, path_in},
    load, mock_carried, mock_files,
    naming::{EXTENSION, slug, taken},
    raw_text::{
        compose, kind_name, kind_of_content, name_in, normalized, parse_map, put_text,
        read_or_empty, read_seen, with_line, written_id,
    },
};
use crate::{Doc, Kind, tree::may_be_path_id};

/// An item file: kind first, without `id`, `order` or secret values.
pub type Content = Map<String, Value>;

#[derive(Clone, Debug, PartialEq)]
pub struct Raw {
    /// `None` when the file records no ID, or one another file already has.
    pub id: Option<String>,
    /// The item's kind, inferred from where it sits when the file does not say.
    pub place: Kind,
    pub parent: Option<String>,
    pub order: i64,
    pub path: PathBuf,
    /// Empty when the file cannot be read.
    pub content: Option<Content>,
}

impl Workspace {
    pub fn raw(&self, id: &str) -> Result<Raw, StoreError> {
        let entry = self.get(id)?;
        let bytes = match entry.stamp {
            Some(_) => read_seen(&entry.path, id)?,
            None => read_or_empty(&entry.path)?,
        };
        let written = written_id(&bytes);
        let content = if entry.problem.is_some() {
            None
        } else {
            let map = parse_map(&bytes).unwrap_or_else(|| {
                // A folder without a description file still takes the directory's name.
                Map::from_iter([("name".to_owned(), entry.doc.name().into())])
            });
            let mut content = normalized(entry.kind, map);
            if entry.kind == Kind::Mock {
                let files = entry.path.parent().map(mock_carried::read);
                if let Some(files) = files.filter(|files| !files.is_empty()) {
                    content.insert(mock_carried::KEY.into(), files.into());
                }
            }
            Some(content)
        };
        Ok(Raw {
            id: written.filter(|written| written == id),
            place: entry.kind,
            parent: entry.parent.clone(),
            order: entry.order.min(LAST),
            path: entry.path.clone(),
            content,
        })
    }

    /// Creates, overwrites or moves an item with exactly the given content and order. Unlike
    /// `save`, it allows the kind to change and does not renumber anything. Empty `content` only
    /// moves, keeping the text in the file even when it is broken.
    pub fn put_raw(
        &mut self,
        id: &str,
        parent: Option<&str>,
        order: i64,
        content: Option<&Content>,
    ) -> Result<PathBuf, StoreError> {
        match self.entries.get(id).cloned() {
            Some(entry) => self.overwrite(&entry, parent, order, content),
            None => {
                let content = content.ok_or_else(|| StoreError::NotFound(id.to_owned()))?;
                self.create_raw(id, parent, order, content)
            }
        }
    }

    fn create_raw(
        &mut self,
        id: &str,
        parent: Option<&str>,
        order: i64,
        content: &Content,
    ) -> Result<PathBuf, StoreError> {
        let kind = kind_of_content(content)?;
        self.check_place(
            kind,
            &Place {
                parent: parent.map(str::to_owned),
                index: None,
            },
        )?;
        let home = if id == GLOBALS {
            self.root.join(GLOBALS).with_extension(EXTENSION)
        } else {
            let dir = self.children_dir(kind, parent)?;
            disk::make_dir(&dir)?;
            dir.join(file_name(name_in(content), kind, &taken(&dir)))
        };
        let path = path_in(kind, &home);
        let (yaml, files) = split(kind, content);
        if kind == Kind::Mock {
            mock_carried::write(&home, files.as_ref())?;
        }
        put_text(&path, &compose(id, order, &yaml, None)?)?;
        if id == GLOBALS {
            self.reload()?;
        } else {
            self.graft(&[(kind, home)], parent)?;
        }
        Ok(path)
    }

    fn overwrite(
        &mut self,
        entry: &Entry,
        parent: Option<&str>,
        order: i64,
        content: Option<&Content>,
    ) -> Result<PathBuf, StoreError> {
        let kind = match content {
            Some(content) => kind_of_content(content)?,
            None => entry.kind,
        };
        let same_shelf = kind == entry.kind || (kind.is_item() && entry.kind.is_item());
        if !same_shelf {
            return Err(StoreError::Refused(
                "the type of this item cannot be changed".into(),
            ));
        }
        self.check_place(
            kind,
            &Place {
                parent: parent.map(str::to_owned),
                index: None,
            },
        )?;
        let inside = |target: &str| self.lineage(target).iter().any(|up| up.id == entry.id);
        if parent.is_some_and(inside) {
            return Err(StoreError::Refused(
                "a folder cannot be moved into itself".into(),
            ));
        }
        let home = entry.home().to_owned();
        let split = content.map(|content| split(kind, content));
        let files = split.as_ref().map(|(_, files)| files.as_ref());
        let content = split.as_ref().map(|(yaml, _)| yaml);
        if let Some(files) = files
            && kind == Kind::Mock
        {
            mock_carried::check(&home, files)?;
        }
        let target = if entry.id == GLOBALS {
            home.clone()
        } else {
            let dir = self.children_dir(kind, parent)?;
            let name = content.map_or_else(|| entry.doc.name(), name_in);
            if home.parent() == Some(dir.as_path()) && slug(name) == slug(entry.doc.name()) {
                home.clone()
            } else {
                disk::make_dir(&dir)?;
                dir.join(file_name(name, kind, &taken(&dir)))
            }
        };
        let moved = target != home;
        if moved && home.exists() {
            disk::relocate(&home, &target)?;
        }
        let path = if moved {
            path_in(kind, &target)
        } else {
            entry.path.clone()
        };
        // Write the code before `mock.yaml`, so stopping halfway loses no code.
        if let Some(files) = files
            && kind == Kind::Mock
        {
            mock_carried::write(&target, files)?;
        }
        let old = read_or_empty(&path)?;
        let old = String::from_utf8_lossy(&old);
        let current = parse_map(old.as_bytes()).map(|map| normalized(kind, map));
        let text = match content {
            // When only the position changes, edit just the order line, keeping comments and
            // layout.
            Some(content) if entry.problem.is_none() && current.as_ref() == Some(content) => {
                with_line(&old, "order", &order.to_string())
                    .map_or_else(|| compose(&entry.id, order, content, Some(&old)), Ok)?
            }
            Some(content) => compose(&entry.id, order, content, Some(&old))?,
            None if entry.problem.is_none() => {
                with_line(&old, "order", &order.to_string()).unwrap_or_else(|| old.clone().into())
            }
            None => old.clone().into(),
        };
        if text != old {
            put_text(&path, &text)?;
        }
        if moved && entry.kind.is_group() {
            self.reload()?;
        } else {
            self.refresh(entry, &path, parent)?;
        }
        Ok(path)
    }

    /// Reads back just the file written. Reading the whole workspace after each received item would
    /// make downloading a large workspace take minutes.
    fn refresh(
        &mut self,
        old: &Entry,
        path: &Path,
        parent: Option<&str>,
    ) -> Result<(), StoreError> {
        let mut fresh = load::read_file(old.kind, path)?;
        fresh.id.clone_from(&old.id);
        fresh.parent = parent.map(str::to_owned);
        fresh.children.clone_from(&old.children);
        let kind = fresh.kind;
        self.entries.insert(old.id.clone(), fresh);
        if old.id != GLOBALS {
            let mut before = self.siblings(old.parent.as_deref(), old.kind).to_vec();
            before.retain(|id| *id != old.id);
            self.arrange(old.parent.as_deref(), old.kind, before);
            let mut after = self.siblings(parent, kind).to_vec();
            after.push(old.id.clone());
            self.arrange(parent, kind, after);
        }
        self.unseen.add(&Change {
            changed: vec![old.id.clone()],
            moved: old.parent.as_deref() != parent,
            ..Change::default()
        });
        Ok(())
    }

    /// A file without an ID, or with one another file has, gets the ID in use written in, so
    /// renaming it does not make it a different item. Returns the number of files written.
    pub fn write_missing_ids(&mut self) -> Result<usize, StoreError> {
        // An ID derived from the path only appears when the file cannot state its own.
        let suspects: Vec<Entry> = (self.entries.values())
            .filter(|entry| entry.id != GLOBALS && entry.problem.is_none())
            .filter(|entry| may_be_path_id(&entry.id))
            .filter(|entry| entry.id == crate::id_from(&self.relative(&entry.path)))
            .cloned()
            .collect();
        let mut written = 0;
        for entry in suspects {
            let bytes = read_or_empty(&entry.path)?;
            if written_id(&bytes).is_some_and(|id| id == entry.id) {
                continue;
            }
            let text = if bytes.is_empty() {
                // A mock without a description file is just an unknown folder.
                if !entry.kind.is_group() {
                    continue;
                }
                let content = Map::from_iter([
                    ("kind".to_owned(), kind_name(entry.kind).into()),
                    ("name".to_owned(), entry.doc.name().into()),
                ]);
                compose(&entry.id, entry.order.min(LAST), &content, None)?
            } else {
                let old = String::from_utf8_lossy(&bytes);
                match with_line(&old, "id", &entry.id) {
                    Some(text) => text,
                    None => continue,
                }
            };
            put_text(&entry.path, &text)?;
            written += 1;
        }
        if written > 0 {
            self.reload()?;
        }
        Ok(written + self.write_missing_monitor_ids()?)
    }

    fn relative(&self, path: &Path) -> String {
        load::relative(&self.root, path).into_owned()
    }
}

/// Separates what goes into the description file from a mock's accompanying files.
fn split(kind: Kind, content: &Content) -> (Content, Option<Value>) {
    let mut yaml = content.clone();
    let files = (kind == Kind::Mock)
        .then(|| yaml.shift_remove(mock_carried::KEY))
        .flatten();
    (yaml, files)
}

/// What [`Workspace::raw`] would read after `doc` is written to file.
pub fn content_of(doc: &Doc) -> Result<Content, StoreError> {
    let text = disk::encode("x", 0, doc)?;
    let map = parse_map(text.as_bytes()).unwrap_or_default();
    let mut content = normalized(doc.kind(), map);
    let files: Map<String, Value> = (mock_files::texts(doc)?.into_iter())
        .map(|(path, code)| (path.to_string_lossy().into_owned(), code.into()))
        .collect();
    if !files.is_empty() {
        content.insert(mock_carried::KEY.into(), files.into());
    }
    Ok(content)
}

/// Content as YAML, as the user reads it in the file, without the kind line.
pub fn content_yaml(content: &Content) -> Result<String, StoreError> {
    let mut rest = content.clone();
    rest.shift_remove("kind");
    disk::to_yaml(&rest)
}

/// Reads the text the user edited from [`content_yaml`]. The app's items are checked as when
/// reading a file, while unknown keys are kept.
pub fn content_from_yaml(kind: &str, text: &str) -> Result<Content, StoreError> {
    let refused = |problem: Problem| {
        // Most messages name their place already. The rest only carry the line beside them.
        let is_placed = problem.message.contains("line ");
        StoreError::Refused(match problem.line {
            Some(line) if !is_placed => format!("line {line}: {}", problem.message),
            _ => problem.message,
        })
    };
    let mut map: Content = disk::parse(text).map_err(refused)?;
    map.shift_remove("kind");
    if let Ok(known) = serde_json::from_value::<Kind>(kind.into()) {
        // The kind goes last, so a line named in an error is the line the user sees.
        let mut whole = map.clone();
        whole.insert("kind".to_owned(), kind.into());
        disk::decode(known, disk::to_yaml(&whole)?.as_bytes()).map_err(refused)?;
    }
    let mut content = Map::from_iter([("kind".to_owned(), kind.into())]);
    content.extend(map);
    Ok(content)
}

/// Waits until these files are really on disk.
pub fn settle_files(paths: &[PathBuf]) -> Result<(), StoreError> {
    for path in paths {
        let Ok(file) = fs::File::open(path) else {
            continue;
        };
        rustix::fs::fsync(&file).map_err(|error| disk::at(path)(error.into()))?;
    }
    // On macOS only `sync_all` forces the drive to really write, and once is enough for every file.
    match paths.iter().rev().find(|path| path.exists()) {
        Some(last) => disk::flush(last),
        None => Ok(()),
    }
}
