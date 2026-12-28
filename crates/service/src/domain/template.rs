//! Collection templates: built into the app, or saved by the user on this machine.

mod scrub;

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_store::{Doc, Kind, Place, StoreError, Tree, VariableDoc, new_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::{grpc::carry, item::ItemTree},
    route::Route,
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("template.list", list),
        Route::new("template.read", read),
        Route::new("template.use", apply),
        Route::new("template.save", save),
        Route::new("template.remove", remove),
    ]
}

macro_rules! built_in {
    ($($id:literal),* $(,)?) => {
        &[$(($id, include_str!(concat!("../templates/", $id, ".json")))),*]
    };
}

/// `[[Vietnamese||English]]` text is chosen by the app language at read time.
const BUILT_IN: &[(&str, &str)] = built_in![
    "crud-rest",
    "login-token",
    "api-key",
    "pagination",
    "files",
    "webhook",
    "graphql",
    "health-check",
];

/// Language of a built-in template. Only the UI knows which it shows, since users may follow the
/// operating system.
#[derive(Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum TemplateLanguage {
    Vi,
    En,
}

/// File content of a template.
#[derive(Clone, Serialize, Deserialize)]
struct Template {
    name: String,
    #[serde(default)]
    about: String,
    /// Variables asked of the user on creation.
    #[serde(default)]
    ask: Vec<String>,
    tree: Branch,
    /// gRPC definition files the template needs: workspace path and base64 content.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    files: BTreeMap<String, String>,
}

/// Like `Tree` without IDs, since each use makes a new collection.
#[derive(Clone, Serialize, Deserialize)]
struct Branch {
    doc: Doc,
    #[serde(default)]
    children: Vec<Branch>,
}

impl Branch {
    fn plant(mut self) -> Tree {
        if let Doc::Request(request) = &mut self.doc {
            request.renew_examples();
        }
        Tree {
            id: new_id(),
            doc: self.doc.into(),
            children: self.children.into_iter().map(Self::plant).collect(),
        }
    }

    fn requests(&self) -> usize {
        let own = usize::from(self.doc.kind().is_item());
        own + self.children.iter().map(Self::requests).sum::<usize>()
    }
}

#[derive(Serialize, TS)]
struct TemplateInfo {
    id: String,
    name: String,
    about: String,
    /// Saved by the user, so deletable.
    mine: bool,
    /// Requests inside.
    requests: usize,
    /// Why this template cannot be used.
    problem: Option<String>,
}

#[derive(Deserialize, TS)]
struct ListTemplates {
    language: TemplateLanguage,
}

async fn list(ctx: Ctx, params: ListTemplates) -> Result<Vec<TemplateInfo>, ApiError> {
    let mut found = vec![];
    for id in saved_ids(&folder(&ctx))? {
        found.push(describe(&ctx, id, params.language, true));
    }
    found.sort_by_key(|one| one.name.to_lowercase());
    let built_in = BUILT_IN.iter();
    found.extend(built_in.map(|(id, _)| describe(&ctx, (*id).to_owned(), params.language, false)));
    Ok(found)
}

fn describe(ctx: &Ctx, id: String, language: TemplateLanguage, mine: bool) -> TemplateInfo {
    match load(ctx, &id, language) {
        Ok(template) => TemplateInfo {
            requests: template.tree.requests(),
            name: template.name,
            about: template.about,
            problem: None,
            id,
            mine,
        },
        Err(error) => TemplateInfo {
            name: id.clone(),
            about: String::new(),
            requests: 0,
            problem: Some(error.message),
            id,
            mine,
        },
    }
}

#[derive(Deserialize, TS)]
struct TemplateId {
    id: String,
}

/// A blank the user fills before creating the collection.
#[derive(Serialize, TS)]
struct Blank {
    name: String,
    label: String,
    value: String,
    secret: bool,
}

#[derive(Serialize, TS)]
struct TemplateView {
    name: String,
    about: String,
    ask: Vec<Blank>,
    tree: ItemTree,
}

#[derive(Deserialize, TS)]
struct ReadTemplate {
    id: String,
    language: TemplateLanguage,
}

async fn read(ctx: Ctx, params: ReadTemplate) -> Result<TemplateView, ApiError> {
    let template = load(&ctx, &params.id, params.language)?;
    let known = variables(&template.tree.doc);
    let ask = template.ask.iter().filter_map(|name| {
        let variable = known.iter().find(|variable| variable.name == *name)?;
        Some(Blank {
            name: name.clone(),
            label: variable.description.clone(),
            value: variable.value.as_ref().map(text_of).unwrap_or_default(),
            secret: variable.secret,
        })
    });
    Ok(TemplateView {
        ask: ask.collect(),
        tree: ItemTree::from(&template.tree.plant()),
        name: template.name,
        about: template.about,
    })
}

fn variables(doc: &Doc) -> &[VariableDoc] {
    match doc {
        Doc::Collection(doc) => &doc.variables,
        _ => &[],
    }
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[derive(Deserialize, TS)]
struct UseTemplate {
    id: String,
    /// Name of the new collection.
    name: String,
    /// Values for the variables the template asks.
    values: BTreeMap<String, String>,
    language: TemplateLanguage,
}

#[derive(Serialize, TS)]
struct TemplateUsed {
    id: String,
    /// Definition files the workspace already had with other content, so kept.
    kept: Vec<String>,
}

async fn apply(ctx: Ctx, params: UseTemplate) -> Result<TemplateUsed, ApiError> {
    let mut template = load(&ctx, &params.id, params.language)?;
    let mut secrets = vec![];
    if let Doc::Collection(doc) = &mut template.tree.doc {
        doc.name = params.name.trim().to_owned();
        for variable in &mut doc.variables {
            let Some(value) = params.values.get(&variable.name) else {
                continue;
            };
            if variable.secret {
                secrets.push((variable.name.clone(), value.clone()));
            } else {
                variable.value = Some(value.clone().into());
            }
        }
        if doc.name.is_empty() {
            return Err(ApiError::invalid("the collection needs a name"));
        }
    }
    let tree = template.tree.plant();
    let root = ctx.space()?.root.clone();
    let packed = template.files.into_iter().filter_map(|(path, content)| {
        let content = STANDARD.decode(content).ok()?;
        Some((path, content))
    });
    let carried = carry::unpack(&root, packed.collect())?;
    let added = carried.files;
    let id = ctx
        .files(move |files| files.insert(&tree, &Place::default()))
        .await
        .inspect_err(|_| carry::discard(&root, &added))?;
    for (name, value) in secrets.iter().filter(|(_, value)| !value.is_empty()) {
        ctx.set_value(&id, name, &value.as_str().into(), true)?;
    }
    Ok(TemplateUsed {
        id,
        kept: carried.kept,
    })
}

#[derive(Deserialize, TS)]
struct SaveTemplate {
    /// The collection becoming the template.
    item: String,
    name: String,
    about: String,
}

#[derive(Serialize, TS)]
struct SavedTemplate {
    id: String,
    /// Names of places blanked because they looked secret.
    blanked: Vec<String>,
}

async fn save(ctx: Ctx, params: SaveTemplate) -> Result<SavedTemplate, ApiError> {
    let name = params.name.trim().to_owned();
    if name.is_empty() {
        return Err(ApiError::invalid("the template needs a name"));
    }
    let item = params.item.clone();
    let tree = ctx
        .files(move |files| match files.get(&item)?.kind {
            Kind::Collection => files.tree(&item),
            _ => Err(StoreError::Refused(
                "only a whole collection can be saved as a template".into(),
            )),
        })
        .await?;
    let root = ctx.space()?.root.clone();
    let files = carry::pack(&root, &carry::definitions_of(std::slice::from_ref(&tree)))
        .into_iter()
        .map(|(path, content)| (path, STANDARD.encode(content)))
        .collect();
    let mut scrub = scrub::Scrub::new(known_secrets(&ctx, &params.item)?);
    let branch = scrub.tree(&tree);
    let known = variables(&branch.doc).iter();
    let template = Template {
        ask: known.map(|variable| variable.name.clone()).collect(),
        about: params.about.trim().to_owned(),
        tree: branch,
        name,
        files,
    };
    let id = new_id();
    write(
        &folder(&ctx),
        &id,
        &serde_json::to_string_pretty(&template)?,
    )?;
    Ok(SavedTemplate {
        id,
        blanked: scrub.blanked(),
    })
}

/// The collection's secret values, in case the user also typed them into requests.
fn known_secrets(ctx: &Ctx, collection: &str) -> Result<Vec<String>, ApiError> {
    let owner = ctx.secret_owner(collection)?;
    let mut values = vec![];
    for row in ctx.db().secrets(&owner)? {
        values.extend(ctx.db().secret(ctx.app.key()?, &owner, &row.name)?);
    }
    Ok(values)
}

async fn remove(ctx: Ctx, params: TemplateId) -> Result<(), ApiError> {
    let folder = folder(&ctx);
    if !saved_ids(&folder)?.contains(&params.id) {
        return Err(ApiError::not_found("this template no longer exists"));
    }
    fs::remove_file(path(&folder, &params.id)).map_err(|error| unusable(&error))
}

fn folder(ctx: &Ctx) -> PathBuf {
    ctx.app.data_dir().join("templates")
}

fn path(folder: &Path, id: &str) -> PathBuf {
    folder.join(id).with_extension("json")
}

fn saved_ids(folder: &Path) -> Result<Vec<String>, ApiError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(unusable(&error)),
    };
    let paths = entries.filter_map(|entry| Some(entry.ok()?.path()));
    Ok(paths
        .filter(|path| path.extension().is_some_and(|end| end == "json"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect())
}

fn write(folder: &Path, id: &str, text: &str) -> Result<(), ApiError> {
    let path = path(folder, id);
    let draft = path.with_extension("tmp");
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&draft, text))
        .and_then(|()| fs::rename(&draft, path))
        .map_err(|error| unusable(&error))
}

fn unusable(error: &io::Error) -> ApiError {
    ApiError::refused(format!("cannot use the app's template directory: {error}"))
}

fn load(ctx: &Ctx, id: &str, language: TemplateLanguage) -> Result<Template, ApiError> {
    if let Some((_, text)) = BUILT_IN.iter().find(|(known, _)| *known == id) {
        let value = localize(serde_json::from_str(text)?, language);
        return Ok(serde_json::from_value(value)?);
    }
    let folder = folder(ctx);
    // Only opens files in the list, so a strange ID cannot lead outside this directory.
    if !saved_ids(&folder)?.iter().any(|known| known == id) {
        return Err(ApiError::not_found("this template no longer exists"));
    }
    let text = fs::read_to_string(path(&folder, id)).map_err(|error| unusable(&error))?;
    serde_json::from_str(&text)
        .map_err(|error| ApiError::refused(format!("this template's file is damaged: {error}")))
}

/// Built-in templates write scripts and bodies as arrays of lines for readability; here they are
/// joined.
fn localize(value: Value, language: TemplateLanguage) -> Value {
    match value {
        Value::String(text) => pick(&text, language).into(),
        Value::Array(items) => items
            .into_iter()
            .map(|item| localize(item, language))
            .collect(),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(key, value)| {
                let value = localize(value, language);
                let value = match value.as_array().filter(|_| is_long_text(&key)) {
                    Some(lines) => {
                        let lines: Vec<&str> = lines.iter().filter_map(Value::as_str).collect();
                        lines.join("\n").into()
                    }
                    None => value,
                };
                (key, value)
            })
            .collect(),
        other => other,
    }
}

fn is_long_text(key: &str) -> bool {
    matches!(key, "beforeRequest" | "afterResponse" | "text" | "query")
}

fn pick(text: &str, language: TemplateLanguage) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("[[") {
        out.push_str(before);
        let Some((vi, en, after)) = after.split_once("]]").and_then(|(both, after)| {
            let (vi, en) = both.split_once("||")?;
            Some((vi, en, after))
        }) else {
            out.push_str("[[");
            rest = after;
            continue;
        };
        out.push_str(match language {
            TemplateLanguage::Vi => vi,
            TemplateLanguage::En => en,
        });
        rest = after;
    }
    out + rest
}
