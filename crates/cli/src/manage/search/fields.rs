//! The fields `--filter` can ask about.

use s1post_store::{BodyKind, Doc, Entry, Kind, Workspace};

use crate::{args::SearchKind, manage::find};

pub(super) const FIELDS: [&str; 17] = [
    "kind",
    "name",
    "method",
    "url",
    "tag",
    "auth",
    "collection",
    "path",
    "variable",
    "id",
    "type",
    "workspaceid",
    "collectionid",
    "requestid",
    "environmentid",
    "datasetid",
    "mockid",
];

pub(super) fn kind_of(kind: Kind) -> Option<SearchKind> {
    match kind {
        Kind::Request | Kind::WebSocket | Kind::Grpc => Some(SearchKind::Request),
        Kind::Collection => Some(SearchKind::Collection),
        Kind::Folder => Some(SearchKind::Folder),
        Kind::Environment => Some(SearchKind::Environment),
        Kind::Mock => Some(SearchKind::Mock),
        Kind::Dataset => Some(SearchKind::Dataset),
    }
}

pub(super) fn values(files: &Workspace, entry: &Entry, field: &str) -> Vec<String> {
    let doc = entry.doc.as_ref();
    let trail = find::trail(files, &entry.id);
    match (field, doc) {
        ("kind", _) => kind_of(entry.kind)
            .and_then(|kind| serde_json::to_value(kind).ok())
            .and_then(|kind| kind.as_str().map(str::to_owned))
            .into_iter()
            .collect(),
        ("name", _) => vec![doc.name().to_owned()],
        ("path", _) => vec![trail.join("/")],
        ("collection", _) => match entry.kind {
            Kind::Environment | Kind::Mock | Kind::Dataset => vec![],
            _ => trail.into_iter().take(1).collect(),
        },
        ("id", _) => vec![entry.id.clone()],
        ("workspaceid", _) => vec![files.manifest().id.clone()],
        ("collectionid", _) => match entry.kind {
            Kind::Environment | Kind::Mock | Kind::Dataset => vec![],
            _ => files
                .lineage(&entry.id)
                .last()
                .map(|top| top.id.clone())
                .into_iter()
                .collect(),
        },
        ("requestid", _) => own_id(entry, SearchKind::Request),
        ("environmentid", _) => own_id(entry, SearchKind::Environment),
        ("datasetid", _) => own_id(entry, SearchKind::Dataset),
        ("mockid", _) => own_id(entry, SearchKind::Mock),
        ("type", Doc::Request(doc)) => vec![match doc.body.kind {
            BodyKind::GraphQl => "graphql-request".to_owned(),
            _ => "http-request".to_owned(),
        }],
        ("type", Doc::WebSocket(_)) => vec!["ws-raw-request".to_owned()],
        ("type", Doc::Grpc(_)) => vec!["grpc-request".to_owned()],
        ("method", Doc::Request(doc)) => vec![doc.method.clone()],
        ("url", Doc::Request(doc)) => vec![doc.url.clone()],
        ("url", Doc::WebSocket(doc)) => vec![doc.url.clone()],
        ("url", Doc::Grpc(doc)) => vec![doc.url.clone()],
        ("tag", Doc::Request(doc)) => doc.tags.clone(),
        ("tag", Doc::Folder(doc)) => doc.tags.clone(),
        ("tag", Doc::Collection(doc)) => doc.tags.clone(),
        ("auth", Doc::Request(doc)) => doc.auth.iter().map(|auth| auth.kind.clone()).collect(),
        ("auth", Doc::Folder(doc)) => doc.auth.iter().map(|auth| auth.kind.clone()).collect(),
        ("auth", Doc::Collection(doc)) => doc.auth.iter().map(|auth| auth.kind.clone()).collect(),
        ("variable", Doc::Environment(doc)) => {
            doc.variables.iter().map(|one| one.name.clone()).collect()
        }
        ("variable", Doc::Collection(doc)) => {
            doc.variables.iter().map(|one| one.name.clone()).collect()
        }
        _ => vec![],
    }
}

/// The item's ID, when it really is of the kind the field asks about.
fn own_id(entry: &Entry, wanted: SearchKind) -> Vec<String> {
    let fits = kind_of(entry.kind) == Some(wanted);
    fits.then(|| entry.id.clone()).into_iter().collect()
}
