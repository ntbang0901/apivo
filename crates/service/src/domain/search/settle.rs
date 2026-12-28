//! Parts of a document that must follow a text replace, as when the user types in the editor.

use s1post_model::UrlDef;
use s1post_store::{CommonMut, Doc, Field};

/// Drops empty and duplicate tags.
pub(super) fn tags(doc: &mut Doc) {
    let tags = match doc {
        Doc::Collection(doc) => &mut doc.tags,
        Doc::Folder(doc) => &mut doc.tags,
        Doc::Request(doc) => &mut doc.tags,
        Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => return,
        Doc::WebSocket(doc) => &mut doc.tags,
        Doc::Grpc(doc) => &mut doc.tags,
    };
    let mut kept: Vec<String> = vec![];
    for tag in tags.drain(..) {
        let tag = tag.trim();
        if !tag.is_empty() && !kept.iter().any(|one| one == tag) {
            kept.push(tag.to_owned());
        }
    }
    *tags = kept;
}

/// `before` is the URL before replacing. What follows `?` goes back to the params table, and
/// `:name` segment values follow the new name.
pub(super) fn url(before: &str, doc: CommonMut<'_>) {
    let (before, mut after) = (UrlDef::parse(before), UrlDef::parse(doc.url));
    if before.query.is_empty()
        && !after.query.is_empty()
        && let Some(params) = doc.params
    {
        let added = std::mem::take(&mut after.query)
            .into_iter()
            .map(|param| Field {
                name: param.key,
                value: param.value,
                ..Field::default()
            });
        params.splice(..0, added);
        *doc.url = after.text();
    }
    let names = |url: &UrlDef| -> Vec<String> {
        let names = url.variables.iter();
        names.map(|variable| variable.key.clone()).collect()
    };
    let names_after = names(&after);
    if let Some(path_params) = doc.path_params
        && names(&before) != names_after
    {
        *path_params = follow(&names_after, path_params);
    }
}

fn follow(names: &[String], old: &[Field]) -> Vec<Field> {
    let place = |index: usize| {
        let is_renamed = |field: &&Field| names.len() == old.len() && !names.contains(&field.name);
        old.get(index).filter(is_renamed)
    };
    let row = |(index, name): (usize, &String)| {
        let known = old.iter().find(|field| field.name == *name);
        Field {
            name: name.clone(),
            ..known
                .or(place(index))
                .cloned()
                .unwrap_or_else(|| Field::new("", ""))
        }
    };
    names.iter().enumerate().map(row).collect()
}
