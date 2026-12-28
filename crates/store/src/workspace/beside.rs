//! Monitors read and written exactly as in the file, for sync.

use std::path::PathBuf;

use serde_json::{Map, Value};

use super::{
    Content, StoreError, Workspace, disk,
    monitor::MONITORS,
    naming::{EXTENSION, free_name, slug, taken},
    raw_text::{parse_map, put_text, read_or_empty, read_seen, with_line, written_id},
};

/// The kind written in a monitor's content while it travels between machines.
pub const MONITOR_KIND: &str = "monitor";

impl Workspace {
    /// A monitor's content as in the file, `None` when the file is broken.
    pub fn raw_monitor(&self, id: &str) -> Result<Option<Content>, StoreError> {
        let entry = self.monitor(id)?;
        if entry.problem.is_some() {
            return Ok(None);
        }
        let mut map = parse_map(&read_seen(&entry.path, id)?).unwrap_or_default();
        for key in ["kind", "id"] {
            map.shift_remove(key);
        }
        let mut content = Map::from_iter([("kind".to_owned(), MONITOR_KIND.into())]);
        content.extend(map);
        content
            .entry("name")
            .or_insert_with(|| entry.doc.name.clone().into());
        Ok(Some(content))
    }

    /// Creates or overwrites a monitor with exactly the given content, keeping the ID.
    pub fn put_raw_monitor(&mut self, id: &str, content: &Content) -> Result<PathBuf, StoreError> {
        let mut map = Map::from_iter([("id".to_owned(), Value::String(id.to_owned()))]);
        let mut rest = content.clone();
        rest.shift_remove("kind");
        rest.shift_remove("id");
        map.extend(rest);
        let text = disk::to_yaml(&map)?;
        let name = content.get("name").and_then(Value::as_str);
        let name = name.unwrap_or_default();
        let dir = self.root.join(MONITORS);
        let old = self.monitor(id).ok().map(|entry| {
            let renamed = slug(name) != slug(&entry.doc.name);
            (entry.path.clone(), renamed)
        });
        let path = match old {
            Some((path, false)) => path,
            old => {
                disk::make_dir(&dir)?;
                let fresh = dir
                    .join(free_name(name, &taken(&dir)))
                    .with_extension(EXTENSION);
                if let Some((path, _)) = old {
                    disk::relocate(&path, &fresh)?;
                }
                fresh
            }
        };
        put_text(&path, &text)?;
        self.reload_monitors()?;
        Ok(path)
    }

    /// A hand-written monitor file without an ID gets the ID in use written in, or renaming the
    /// file would make it another monitor on the other machine.
    pub(super) fn write_missing_monitor_ids(&mut self) -> Result<usize, StoreError> {
        let mut written = 0;
        for entry in self.monitors().to_vec() {
            if entry.problem.is_some() {
                continue;
            }
            let bytes = read_or_empty(&entry.path)?;
            if written_id(&bytes).is_some_and(|id| id == entry.id) {
                continue;
            }
            if let Some(text) = with_line(&String::from_utf8_lossy(&bytes), "id", &entry.id) {
                put_text(&entry.path, &text)?;
                written += 1;
            }
        }
        if written > 0 {
            self.reload_monitors()?;
        }
        Ok(written)
    }
}
