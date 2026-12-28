//! `s1post collection`, `folder` and `request`.

use anyhow::{Result, anyhow, bail};
use s1post_core::plural;
use s1post_store::{CollectionDoc, Doc, FolderDoc, Kind, Place};
use serde_json::json;

use super::{
    change::{self, Shared},
    find, guard,
    input::Input,
    out::Out,
    score,
    space::Space,
    trash,
};
use crate::{
    args::{CollectionCommand, FolderCommand, RequestChange, RequestCommand, SharedChange},
    fail::{Code, Fail},
};

mod grpc;
mod show;
mod socket;

pub use show::method;
use show::{below, collections, get_request, group, list, within};

const GROUPS: [Kind; 2] = [Kind::Collection, Kind::Folder];
/// What stands as a request in the tree: HTTP requests, WebSocket items and gRPC requests.
pub const SENDABLE: [Kind; 3] = [Kind::Request, Kind::WebSocket, Kind::Grpc];

pub async fn collection(command: CollectionCommand, space: &mut Space, out: &Out) -> Result<u8> {
    let find = |space: &Space, key: &str| id(space, key, &[Kind::Collection], "collection");
    match command {
        CollectionCommand::Migrate { .. } => {
            unreachable!("migrate runs before the workspace is opened")
        }
        CollectionCommand::List { filter } => collections(space, out, filter.as_deref())?,
        CollectionCommand::Get { item } => group(space, out, &find(space, &item)?)?,
        CollectionCommand::Score {
            item,
            min_score,
            export,
        } => {
            let id = find(space, &item)?;
            return score::run(space, out, &id, min_score, export.as_deref());
        }
        CollectionCommand::Create {
            name,
            force,
            change,
        } => {
            let mut doc = Doc::Collection(CollectionDoc {
                name: find::normal(&name),
                ..CollectionDoc::default()
            });
            apply_group(space, &mut doc, &change)?;
            if force {
                // The old one is only removed once the new one is sure to save.
                guard::check(space, "", &doc)?;
                throw_twin(space, out, &doc)?;
            }
            create(space, out, doc, None)?;
        }
        CollectionCommand::Update { item, name, change } => {
            let id = find(space, &item)?;
            update_group(space, out, &id, name, &change)?;
        }
        CollectionCommand::Delete { item } => {
            let id = find(space, &item)?;
            delete(space, out, &id).await?;
        }
    }
    Ok(0)
}

pub async fn folder(command: FolderCommand, space: &mut Space, out: &Out) -> Result<u8> {
    let find = |space: &Space, key: &str| id(space, key, &[Kind::Folder], "folder");
    match command {
        FolderCommand::List { place } => {
            let within = within(space, place.as_deref())?;
            list(space, out, &within, &[Kind::Folder], None)?;
        }
        FolderCommand::Get { item } => group(space, out, &find(space, &item)?)?,
        FolderCommand::Create {
            place,
            name,
            change,
        } => {
            let parent = id(space, &place, &GROUPS, "collection or folder")?;
            let mut doc = Doc::Folder(FolderDoc {
                name: find::normal(&name),
                ..FolderDoc::default()
            });
            apply_group(space, &mut doc, &change)?;
            create(space, out, doc, Some(parent))?;
        }
        FolderCommand::Update { item, name, change } => {
            let id = find(space, &item)?;
            update_group(space, out, &id, name, &change)?;
        }
        FolderCommand::Delete { item } => {
            let id = find(space, &item)?;
            delete(space, out, &id).await?;
        }
    }
    Ok(0)
}

pub async fn request(command: RequestCommand, space: &mut Space, out: &Out) -> Result<u8> {
    let find = |space: &Space, key: &str| id(space, key, &SENDABLE, "request");
    match command {
        RequestCommand::List { place, method } => {
            let within = within(space, place.as_deref())?;
            list(space, out, &within, &SENDABLE, method.as_deref())?;
        }
        RequestCommand::Get { item, show_secrets } => {
            get_request(space, out, &find(space, &item)?, show_secrets)?;
        }
        RequestCommand::Create {
            place,
            name,
            kind,
            change,
        } => {
            let parent = id(space, &place, &GROUPS, "collection or folder")?;
            let doc = socket::new_item(&name, kind, &change, &mut Input::new(space.files.root()))?;
            create(space, out, doc, Some(parent))?;
        }
        RequestCommand::Update { item, name, change } => {
            let id = find(space, &item)?;
            edit_request(space, out, &id, name, &change)?;
        }
        RequestCommand::Delete { item } => {
            let id = find(space, &item)?;
            delete(space, out, &id).await?;
        }
    }
    Ok(0)
}

pub fn id(space: &Space, key: &str, kinds: &[Kind], what: &str) -> Result<String> {
    Ok(find::item(&space.files, key, kinds, what)?.id.clone())
}

/// An item that can still be read, with the version on disk.
pub fn open(space: &Space, id: &str) -> Result<(Doc, String)> {
    let entry = space.files.get(id)?;
    if let Some(problem) = &entry.problem {
        let file = find::relative(&space.files, &entry.path);
        bail!("{file} is broken; fix the file first: {}", problem.message);
    }
    Ok((entry.doc.as_ref().clone(), entry.revision.clone()))
}

fn apply_group(space: &Space, doc: &mut Doc, change: &SharedChange) -> Result<()> {
    let shared = match doc {
        Doc::Collection(doc) => Shared {
            description: &mut doc.description,
            tags: &mut doc.tags,
            auth: &mut doc.auth,
            scripts: &mut doc.scripts,
        },
        Doc::Folder(doc) => Shared {
            description: &mut doc.description,
            tags: &mut doc.tags,
            auth: &mut doc.auth,
            scripts: &mut doc.scripts,
        },
        _ => return Err(anyhow!("this is not a collection or folder")),
    };
    change::shared(shared, change, &mut Input::new(space.files.root()))
}

fn rename(doc: &mut Doc, name: Option<String>) {
    let Some(name) = name.map(|name| find::normal(&name)) else {
        return;
    };
    match doc {
        Doc::Collection(doc) => doc.name = name,
        Doc::Folder(doc) => doc.name = name,
        Doc::Request(doc) => doc.name = name,
        Doc::Environment(doc) => doc.name = name,
        Doc::Dataset(doc) => doc.name = name,
        Doc::WebSocket(doc) => doc.name = name,
        Doc::Grpc(doc) => doc.name = name,
        Doc::Mock(doc) => doc.name = name,
    }
}

fn update_group(
    space: &mut Space,
    out: &Out,
    id: &str,
    name: Option<String>,
    change: &SharedChange,
) -> Result<()> {
    let (mut doc, revision) = open(space, id)?;
    let before = doc.clone();
    rename(&mut doc, name);
    apply_group(space, &mut doc, change)?;
    save(space, out, id, &before, doc, &revision)
}

fn edit_request(
    space: &mut Space,
    out: &Out,
    id: &str,
    name: Option<String>,
    change: &RequestChange,
) -> Result<()> {
    let (mut doc, revision) = open(space, id)?;
    let before = doc.clone();
    rename(&mut doc, name);
    let mut input = Input::new(space.files.root());
    match &mut doc {
        Doc::Request(request) => change::request(request, change, &mut input)?,
        Doc::WebSocket(socket) => socket::change(socket, change, &mut input)?,
        Doc::Grpc(call) => grpc::change(call, change, &mut input)?,
        _ => bail!("this is not a request"),
    }
    save(space, out, id, &before, doc, &revision)
}

/// With nothing changed the file is left alone, so Git sees no spurious change.
pub fn save(
    space: &mut Space,
    out: &Out,
    id: &str,
    before: &Doc,
    after: Doc,
    revision: &str,
) -> Result<()> {
    if after.name().is_empty() {
        return Err(Fail::usage("the name cannot be empty").into());
    }
    let changed = *before != after;
    if changed {
        let said = guard::check(space, id, &after)?;
        space.files.save(id, after, Some(revision))?;
        guard::remind(out, said);
    }
    let entry = space.files.get(id)?;
    let mut all = find::view(&space.files, entry);
    all["changed"] = json!(changed);
    out.emit(&all, || {
        let address = find::address(&space.files, id);
        match changed {
            true => format!("Updated {address}"),
            false => format!("{address} is already up to date; nothing to write"),
        }
    })
}

/// `--force`: the old one of the same name goes to the trash. With several there is no telling which is meant.
fn throw_twin(space: &mut Space, out: &Out, doc: &Doc) -> Result<()> {
    let name = find::folded(doc.name());
    let twins: Vec<String> = space
        .files
        .collections()
        .iter()
        .filter(|id| {
            let entry = space.files.get(id);
            entry.is_ok_and(|one| find::folded(one.doc.name()) == name)
        })
        .cloned()
        .collect();
    match twins.len() {
        0 => Ok(()),
        1 => {
            let place = trash::throw(space, &twins)?;
            out.note(&format!("Removed the old one. {place}"));
            Ok(())
        }
        count => Err(Fail::new(
            Code::Ambiguous,
            format!(
                "{count} collections are named \"{}\"; delete the one to replace by its ID and \
                 create it again",
                doc.name()
            ),
        )
        .into()),
    }
}

pub fn create(space: &mut Space, out: &Out, doc: Doc, parent: Option<String>) -> Result<()> {
    if doc.name().is_empty() {
        return Err(Fail::usage("the name cannot be empty").into());
    }
    let kind = doc.kind();
    let name = find::folded(doc.name());
    let beside: Vec<String> = match &parent {
        Some(parent) => space.files.get(parent)?.children.clone(),
        None => space.files.collections().to_vec(),
    };
    let twin = beside.iter().any(|id| {
        let entry = space.files.get(id);
        entry.is_ok_and(|one| one.kind == kind && find::folded(one.doc.name()) == name)
    });
    let place = Place {
        parent,
        index: None,
    };
    let said = guard::check(space, "", &doc)?;
    let id = space.files.add(doc, &place)?;
    guard::remind(out, said);
    let entry = space.files.get(&id)?;
    let address = find::address(&space.files, &id);
    if twin {
        out.note(&format!(
            "Note: an item of that name already exists here. Only the ID {id} identifies the new one"
        ));
    }
    let file = find::relative(&space.files, &entry.path);
    out.emit(&find::view(&space.files, entry), || {
        format!("Created {address} ({file})")
    })
}

async fn delete(space: &mut Space, out: &Out, id: &str) -> Result<()> {
    let entry = space.files.get(id)?;
    let gone = find::view(&space.files, entry);
    let address = find::address(&space.files, id);
    let title = entry.kind.title();
    let inside = below(&space.files, entry).len();
    let extra = match inside {
        0 => String::new(),
        inside => format!(" and {} inside", plural(inside, "item")),
    };
    out.confirm(&format!("Delete {title} \"{address}\"{extra}?"))
        .await?;
    let place = trash::throw(space, &[id.to_owned()])?;
    out.emit(&json!({"deleted": gone, "inside": inside}), || {
        format!("Deleted {title} \"{address}\"{extra}. {place}")
    })
}
