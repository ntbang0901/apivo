//! Dataset cho `pm.datasets` và cho `{{tên}}`.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::Result;
use s1post_dataset::{Given, ScriptData, Shown, chosen, ids, names};
use s1post_runner::Datasets;

use super::{Found, Shelf, visible};

pub struct ForScripts<'a> {
    pub files: &'a [PathBuf],
    pub near: Option<&'a Path>,
    /// Dataset của workspace chứa `near` được dùng trước cái của thư mục đang đứng.
    pub near_first: bool,
    pub allow_outside_files: bool,
    pub named: HashMap<String, String>,
    pub shelf: &'a Shelf,
}

pub struct Scripted {
    pub datasets: Arc<dyn Datasets>,
    /// Tên dataset, nguồn và view ra ID của chúng.
    pub names: Arc<HashMap<String, String>>,
}

/// Đọc hết ngay từ đầu, để file đưa bằng `--dataset` mà sai thì dừng trước khi gửi gì.
pub fn for_scripts(asked: ForScripts<'_>) -> Result<Scripted> {
    // Workspace hỏng không được chặn lần gửi chẳng đụng tới dataset, nên lý do chỉ nói khi script hỏi.
    let (shown, unreadable) = match visible(asked.files, asked.near, asked.near_first) {
        Ok(shown) => (shown, None),
        Err(error) if asked.files.is_empty() => (vec![], Some(format!("{error:#}"))),
        Err(error) => return Err(error),
    };
    let working = shown.iter().filter(|found| found.problem.is_none());
    let table = ids(names(working.map(|found| (found.id.as_str(), &found.doc))));
    let only_given = !asked.files.is_empty();
    let find = move |wanted: &str| {
        if let Some(reason) = &unreadable {
            return Err(format!("chưa đọc được dataset của workspace: {reason}"));
        }
        let picked = chosen(&shown, wanted, |found| (&found.id, &found.doc.name));
        let found: &Found = picked.map_err(|same| match same.len() {
            0 if only_given => {
                format!("không có dataset nào tên {wanted} trong các file đưa bằng --dataset")
            }
            0 => format!("không có dataset nào tên {wanted}"),
            _ => format!("có nhiều dataset tên {wanted}, hãy dùng ID"),
        })?;
        if let Some(problem) = &found.problem {
            return Err(format!("file dataset {wanted} đang hỏng: {problem}"));
        }
        Ok(Shown {
            id: found.id.clone(),
            doc: found.doc.clone(),
            root: found.root.clone(),
        })
    };
    let (cache, allow) = (asked.shelf.clone(), asked.allow_outside_files);
    Ok(Scripted {
        datasets: Arc::new(ScriptData::new(Given {
            find: Box::new(find),
            cache: Box::new(move || cache.cache()),
            store: asked.shelf.results(),
            outside: Box::new(move |_: &Path| allow),
            named: asked.named,
        })),
        names: Arc::new(table),
    })
}
