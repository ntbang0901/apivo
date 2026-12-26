//! Dataset của workspace đang mở, cho `pm.datasets`.

use std::{path::Path, sync::Arc};

use s1post_dataset::{Given, Named, ScriptData, Shown, chosen, names};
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
    let space = ctx.space.clone()?;
    let app = ctx.app.clone();
    let trusting = ctx.clone();
    let find = move |wanted: &str| {
        let root = space.root.clone();
        space
            .edit(&app, |files| {
                let entries = files.datasets().iter().filter_map(|id| files.get(id).ok());
                Ok(shown(entries, wanted))
            })
            .map_err(|error| error.to_string())?
            .map(|(id, doc)| Shown { id, doc, root })
    };
    Some(Arc::new(ScriptData::new(Given {
        find: Box::new(find),
        cache: {
            let ctx = ctx.clone();
            Box::new(move || ctx.dataset_cache())
        },
        store: ctx.app.datasets().results(),
        outside: Box::new(move |file: &Path| {
            trusting
                .trusted_files()
                .is_ok_and(|trusted| trusted.allows(file))
        }),
        env: Box::new(|name| std::env::var(name).ok()),
    })))
}

fn shown<'a>(
    entries: impl Iterator<Item = &'a Entry>,
    wanted: &str,
) -> Result<(String, s1post_store::DatasetDoc), String> {
    let entry =
        chosen(entries, wanted, |entry| (&entry.id, entry.doc.name())).map_err(
            |same| match same.len() {
                0 => format!("không có dataset nào tên {wanted}"),
                _ => format!("có nhiều dataset tên {wanted}, hãy dùng ID"),
            },
        )?;
    if let Some(problem) = &entry.problem {
        return Err(format!(
            "file dataset {wanted} đang hỏng: {}",
            problem.message
        ));
    }
    match entry.doc.as_ref() {
        Doc::Dataset(doc) => Ok((entry.id.clone(), (**doc).clone())),
        _ => Err(format!("{wanted} không phải dataset")),
    }
}
