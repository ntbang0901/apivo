//! Dataset cho `pm.datasets`: các file đưa bằng `--dataset`, không có thì của workspace.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::Result;
use s1post_dataset::{Given, ScriptData, Shown, chosen};
use s1post_runner::Datasets;

use super::{Found, Shelf, find, in_workspace};

pub struct ForScripts<'a> {
    pub files: &'a [PathBuf],
    pub near: Option<PathBuf>,
    pub allow_outside_files: bool,
    pub named: HashMap<String, String>,
    pub shelf: &'a Shelf,
}

/// File đưa bằng `--dataset` được đọc ngay, để file sai thì dừng trước khi gửi gì.
pub fn for_scripts(asked: ForScripts<'_>) -> Result<Arc<dyn Datasets>> {
    let mut given = vec![];
    for file in asked.files {
        given.push(find(&file.to_string_lossy(), None)?);
    }
    let near = asked.near;
    let shown = |found: &Found| Shown {
        id: found.id.clone(),
        doc: found.doc.clone(),
        root: found.root.clone(),
    };
    let find = move |wanted: &str| {
        if given.is_empty() {
            return match in_workspace(wanted, near.as_deref()) {
                Ok(found) => Ok(shown(&found)),
                Err(error) => Err(error.to_string()),
            };
        }
        let picked = chosen(&given, wanted, |found| (&found.id, &found.doc.name));
        picked.map(shown).map_err(|same| match same.len() {
            0 => format!("không có dataset nào tên {wanted} trong các file đưa bằng --dataset"),
            _ => format!("có nhiều dataset tên {wanted}, hãy dùng ID"),
        })
    };
    let (cache, allow) = (asked.shelf.clone(), asked.allow_outside_files);
    let named = asked.named;
    Ok(Arc::new(ScriptData::new(Given {
        find: Box::new(find),
        cache: Box::new(move || cache.cache()),
        store: asked.shelf.results(),
        outside: Box::new(move |_: &Path| allow),
        env: Box::new(move |name| named.get(name).cloned()),
    })))
}
