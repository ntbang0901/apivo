//! View của dataset làm dữ liệu cho các vòng.

use std::{path::Path, sync::Arc};

use anyhow::{Context, Result};
use s1post_core::Scopes;
use s1post_dataset::{Files, RowsOf, variable, view_rows};
use s1post_runner::Rows;

use super::find;
use crate::setup::Setup;

pub struct RowsAsked<'a> {
    pub dataset: &'a str,
    pub view: &'a str,
    pub params: &'a [String],
    /// Thư mục làm việc của lần chạy, để tìm dataset theo tên khi đứng ngoài workspace.
    pub near: Option<&'a Path>,
    pub allow_outside_files: bool,
}

pub fn run_rows(asked: &RowsAsked<'_>, setup: &Setup) -> Result<Rows> {
    let found = find(asked.dataset, asked.near)?;
    let scopes = Scopes {
        environment: setup.environment.clone(),
        globals: setup.globals.clone(),
        ..Scopes::default()
    };
    let env = |name: &str| setup.named.get(name).cloned();
    let known = |name: &str| variable(&scopes, &env, name);
    let outside = |_: &Path| asked.allow_outside_files;
    let files = Files {
        root: &found.root,
        outside: &outside,
    };
    let wanted = RowsOf {
        dataset: &found.doc,
        view: asked.view,
        params: asked.params,
        scopes: &scopes,
    };
    let stop = Arc::default();
    let cache = setup.shelf.cache();
    let rows = view_rows(&cache, files, &wanted, &known, setup.shelf.results(), &stop)
        .with_context(|| format!("dataset {}", found.doc.name))?;
    Ok(Rows::Read(Arc::new(rows)))
}
