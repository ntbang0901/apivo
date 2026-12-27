//! Gom những phần tử được chọn thành thứ để ghi ra, với đúng những giá trị được phép ra file.

mod pick;
mod plain;
mod variables;

use std::{collections::HashMap, sync::Arc};

use s1post_exchange::write::{Export, Omission};
use s1post_runner::Redactor;
use s1post_store::{Doc, GLOBALS, Workspace};
use serde::Serialize;
use ts_rs::TS;

pub use pick::Picked;
pub use plain::{PlainPart, PlainSecret, plain_secrets};
use variables::Variables;

use crate::{
    Error,
    values::{Layer, Values},
};

/// Các biến bí mật của một collection, một môi trường hay của biến toàn cục.
#[derive(Debug, Serialize, TS)]
pub struct SecretsOf {
    pub item: String,
    pub name: String,
    pub variables: Vec<String>,
}

pub struct Gathered {
    pub export: Export,
    /// Tên của thứ đang xuất, để đặt tên file.
    pub title: String,
    pub secrets: Vec<SecretsOf>,
    pub local_values: u32,
    /// Thứ được chọn mà không vào được file.
    pub left_out: Vec<Omission>,
    /// ID của những phần tử được xuất, kèm đường đi tới chúng.
    pub paths: HashMap<String, String>,
    /// Collection chỉ xuất một phần: ID trong file, rồi ID thật trong cây.
    renamed: HashMap<String, String>,
    known: Redactor,
}

impl Gathered {
    pub fn path_of(&self, id: &str) -> String {
        self.paths.get(id).cloned().unwrap_or_default()
    }

    /// ID trong cây của một phần tử trong file.
    pub fn original<'a>(&'a self, id: &'a str) -> &'a str {
        self.renamed.get(id).map_or(id, String::as_str)
    }
}

/// Giá trị nào của máy này được ghi vào file.
#[derive(Clone, Copy, Default)]
pub struct Allowed {
    /// Giá trị của biến bí mật.
    pub secrets: bool,
    /// Giá trị riêng thay cho giá trị chung.
    pub local_values: bool,
}

/// Biết mọi giá trị bí mật máy này giữ, để nhận ra khi chúng bị viết thẳng ở chỗ khác.
pub fn learn_secrets(files: &Workspace, store: Values, known: &mut Redactor) -> Result<(), Error> {
    let ids = files.environments().iter().chain(files.collections());
    let layers = ids.filter_map(|id| Layer::read(files, id));
    for layer in layers.chain([Layer::globals(files)]) {
        for variable in &store.merge(&layer)?.scope.values {
            known.learn_variable(variable);
        }
    }
    Ok(())
}

pub fn gather(
    picked: Picked,
    store: Option<Values>,
    allowed: Allowed,
    known: Redactor,
) -> Result<Gathered, Error> {
    let Picked {
        mut export,
        title,
        paths,
        left_out,
    } = picked;
    let mut values = Variables::new(store, allowed.secrets, allowed.local_values, known);
    let mut renamed = HashMap::new();
    for (tree, layer) in export.collections.iter_mut().zip(&title.layers) {
        if tree.id != *layer {
            renamed.insert(tree.id.clone(), layer.clone());
        }
        if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
            values.apply(layer, &mut doc.variables)?;
        }
    }
    for environment in &mut export.environments {
        values.apply(&environment.id, &mut environment.doc.variables)?;
    }
    if let Some(globals) = &mut export.globals {
        values.apply(GLOBALS, &mut globals.variables)?;
    }
    for place in &mut values.secrets {
        place.name = paths.get(&place.item).cloned().unwrap_or_default();
    }
    Ok(Gathered {
        export,
        title: title.name,
        secrets: values.secrets,
        local_values: values.local_values,
        left_out,
        paths,
        renamed,
        known: values.known,
    })
}
