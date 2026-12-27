//! Gom những phần tử được chọn thành thứ để ghi ra, với đúng những giá trị được phép ra file.

mod pick;
mod values;

use std::{collections::HashMap, sync::Arc};

use s1post_exchange::write::{Export, Omission, Writer};
use s1post_runner::Redactor;
use s1post_store::{Doc, GLOBALS};

use super::{SecretsOf, Selection, plain, plain::PlainSecret};
use crate::{ApiError, ctx::Ctx, domain::scan::Judge};
use pick::Picked;
use values::Values;

pub(super) struct Gathered {
    pub export: Export,
    /// Tên của thứ đang xuất, để đặt tên file.
    pub title: String,
    pub secrets: Vec<SecretsOf>,
    pub local_values: u32,
    pub plain: Vec<PlainSecret>,
    /// Thứ được chọn mà không vào được file.
    pub left_out: Vec<Omission>,
    pub unsaved: Vec<String>,
    paths: HashMap<String, String>,
    /// Collection chỉ xuất một phần: ID trong file, rồi ID thật trong cây.
    renamed: HashMap<String, String>,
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

pub(super) async fn gather(
    ctx: &Ctx,
    selection: Selection,
    writer: &'static dyn Writer,
) -> Result<Gathered, ApiError> {
    let is_everything = selection.items.is_none();
    let items = selection.items.clone();
    let drafts = ctx.db().drafts(&ctx.space()?.id)?;
    let picked = ctx
        .files(move |files| Picked::read(files, items.as_deref()))
        .await?;
    let secrets = selection.secrets == Some(true);
    let local = selection.local_values == Some(true);
    // Bí mật của môi trường không được chọn vẫn có thể bị viết thẳng trong thứ đang xuất. Kho chưa mở
    // được thì chỉ mất phần dò này, không chặn việc xuất.
    let mut known = Redactor::new();
    let _ = ctx.learn_every_secret(&mut known).await;
    let judge = Judge::new(ctx).await?;
    ctx.blocking(move |ctx| {
        let Picked {
            mut export,
            title,
            paths,
            left_out,
        } = picked;
        let mut values = Values::new(ctx, secrets, local, known);
        let mut unsaved = vec![];
        let is_left_out = |id: &String| left_out.iter().any(|one| one.item == *id);
        let ids = paths.keys().filter(|id| !is_left_out(id));
        for id in ids.filter(|id| drafts.contains_key(*id)) {
            unsaved.push(paths[id].clone());
        }
        unsaved.sort();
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
        // Người dùng không gọi tên biến toàn cục, nên không có biến nào thì đừng thêm một file trống.
        if is_everything {
            export
                .globals
                .take_if(|globals| globals.variables.is_empty());
        }
        for place in &mut values.secrets {
            place.name = paths.get(&place.item).cloned().unwrap_or_default();
        }
        let mut gathered = Gathered {
            export,
            title: title.name,
            secrets: values.secrets,
            local_values: values.local_values,
            plain: vec![],
            left_out,
            unsaved,
            paths,
            renamed,
        };
        gathered.plain = plain::find(&gathered, &values.known, &judge, writer)?;
        Ok(gathered)
    })
    .await
}
