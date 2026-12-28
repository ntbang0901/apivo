//! Dataset của workspace đang mở, cho `pm.datasets`.

use std::{collections::HashMap, path::Path, sync::Arc};

use s1post_dataset::{Cache, Given, Named, ResultStore, ScriptData, Shown, chosen, names};
use s1post_runner::Datasets;
use s1post_store::{Doc, Entry};

use crate::ctx::Ctx;

/// Những tên `{{…}}` thay được trong workspace đang mở.
pub(crate) fn dataset_names(ctx: &Ctx) -> Vec<Named> {
    let Some(space) = &ctx.space else {
        return vec![];
    };
    let read = space.edit(&ctx.app, |files| {
        let entries = files.datasets().iter().filter_map(|id| files.get(id).ok());
        let docs = entries.filter_map(|entry| match entry.doc.as_ref() {
            Doc::Dataset(doc) if entry.problem.is_none() => Some((entry.id.as_str(), &**doc)),
            _ => None,
        });
        Ok(names(docs))
    });
    read.unwrap_or_default()
}

/// Script hỏi tới đâu thì đọc tới đó, nên dataset vừa sửa cũng thấy ngay.
pub(crate) fn script_datasets(ctx: &Ctx) -> Option<Arc<dyn Datasets>> {
    ctx.space.as_ref()?;
    let held = ctx.clone();
    Some(datasets_through(ctx.app.datasets().results(), move || {
        Some(held.clone())
    }))
}

/// Như [`script_datasets`] cho thứ mà chính app giữ lâu, nên mỗi lần hỏi mới lấy `ctx`.
pub(crate) fn datasets_through(
    results: ResultStore,
    now: impl Fn() -> Option<Ctx> + Clone + Send + Sync + 'static,
) -> Arc<dyn Datasets> {
    let (find_in, cache_of, trusting) = (now.clone(), now.clone(), now);
    let find = move |wanted: &str| {
        let ctx = find_in().ok_or("the app has quit")?;
        let space = ctx.space.clone().ok_or("the workspace is closed")?;
        let root = space.root.clone();
        space
            .edit(&ctx.app, |files| {
                let entries = files.datasets().iter().filter_map(|id| files.get(id).ok());
                Ok(shown(entries, wanted))
            })
            .map_err(|error| error.to_string())?
            .map(|(id, doc)| Shown { id, doc, root })
    };
    Arc::new(ScriptData::new(Given {
        find: Box::new(find),
        cache: Box::new(move || match cache_of() {
            Some(ctx) => ctx.dataset_cache(),
            // App đã tắt thì câu hỏi dừng ở `find`, không tới đây.
            None => Cache::new(std::env::temp_dir(), 0),
        }),
        store: results,
        outside: Box::new(move |file: &Path| {
            let trusted = trusting().and_then(|ctx| ctx.trusted_files().ok());
            trusted.is_some_and(|trusted| trusted.allows(file))
        }),
        named: HashMap::new(),
    }))
}

fn shown<'a>(
    entries: impl Iterator<Item = &'a Entry>,
    wanted: &str,
) -> Result<(String, s1post_store::DatasetDoc), String> {
    let entry =
        chosen(entries, wanted, |entry| (&entry.id, entry.doc.name())).map_err(
            |same| match same.len() {
                0 => format!("no dataset is named {wanted}"),
                _ => format!("several datasets are named {wanted}; use the ID"),
            },
        )?;
    if let Some(problem) = &entry.problem {
        return Err(format!(
            "the file of dataset {wanted} is broken: {}",
            problem.message
        ));
    }
    match entry.doc.as_ref() {
        Doc::Dataset(doc) => Ok((entry.id.clone(), (**doc).clone())),
        _ => Err(format!("{wanted} is not a dataset")),
    }
}
