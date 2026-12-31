//! A comparison in the shape the window and the agent read.

use apivo_spec::drift::{Area, Change, ChangeKind, Comparison, Part, What};
use apivo_store::{Doc, RequestDoc};
use serde::Serialize;
use ts_rs::TS;

use super::SpecPreview;
use crate::{ApiError, domain::compare};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SpecChangeKind {
    Update,
    Decision,
    New,
    Gone,
    Match,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SpecArea {
    Name,
    Description,
    Url,
    Auth,
    Param,
    PathParam,
    Header,
    Body,
    BodyKey,
    SavedBodies,
    Example,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SpecWhat {
    Added,
    Removed,
    Changed,
    Required,
}

#[derive(Serialize, TS)]
pub(crate) struct SpecPart {
    pub area: SpecArea,
    pub name: String,
    pub what: SpecWhat,
    /// `None` when there is nothing there.
    pub mine: Option<String>,
    pub theirs: Option<String>,
}

#[derive(Serialize, TS)]
pub(crate) struct SpecCandidate {
    pub id: String,
    pub name: String,
    pub url: String,
}

#[derive(Serialize, TS)]
pub(crate) struct SpecChange {
    pub n: u32,
    pub kind: SpecChangeKind,
    pub id: String,
    pub at: String,
    pub name: String,
    pub method: String,
    pub parts: Vec<SpecPart>,
    /// Folders a new request goes into.
    pub folders: Vec<String>,
    /// Only sample data or documentation differs.
    pub sample: bool,
    pub candidates: Vec<SpecCandidate>,
}

fn part(part: &Part) -> SpecPart {
    let area = match part.area {
        Area::Name => SpecArea::Name,
        Area::Description => SpecArea::Description,
        Area::Url => SpecArea::Url,
        Area::Auth => SpecArea::Auth,
        Area::Param => SpecArea::Param,
        Area::PathParam => SpecArea::PathParam,
        Area::Header => SpecArea::Header,
        Area::Body => SpecArea::Body,
        Area::BodyKey => SpecArea::BodyKey,
        Area::SavedBodies => SpecArea::SavedBodies,
        Area::Example => SpecArea::Example,
    };
    let what = match part.what {
        What::Added => SpecWhat::Added,
        What::Removed => SpecWhat::Removed,
        What::Changed => SpecWhat::Changed,
        What::Required => SpecWhat::Required,
    };
    let covered = |value: &Option<String>| {
        let rules = apivo_runner::Redactor::new();
        value.as_ref().map(|value| match part.area {
            Area::Header | Area::Param | Area::PathParam => rules.field(&part.name, value),
            _ => rules.text(value).into_owned(),
        })
    };
    SpecPart {
        area,
        name: part.name.clone(),
        what,
        mine: covered(&part.mine),
        theirs: covered(&part.theirs),
    }
}

pub(crate) fn changes(comparison: &Comparison) -> Vec<SpecChange> {
    comparison
        .changes
        .iter()
        .map(|change| SpecChange {
            n: change.n,
            kind: match change.kind {
                ChangeKind::Update => SpecChangeKind::Update,
                ChangeKind::Decision => SpecChangeKind::Decision,
                ChangeKind::New => SpecChangeKind::New,
                ChangeKind::Gone => SpecChangeKind::Gone,
                ChangeKind::Match => SpecChangeKind::Match,
            },
            id: change.id.clone(),
            at: change.at.clone(),
            name: change.name.clone(),
            method: change.method.clone(),
            sample: change.is_sample(),
            parts: change.parts.iter().map(part).collect(),
            folders: change.folders.clone(),
            candidates: change
                .candidates
                .iter()
                .map(|(id, name, url)| SpecCandidate {
                    id: id.clone(),
                    name: name.clone(),
                    url: url.clone(),
                })
                .collect(),
        })
        .collect()
}

fn yaml(doc: Option<RequestDoc>) -> Result<String, ApiError> {
    let Some(doc) = doc else {
        return Ok(String::new());
    };
    Ok(compare::shown(&Doc::Request(Box::new(doc)), false)?.0)
}

pub(crate) fn preview(change: Change) -> Result<SpecPreview, ApiError> {
    Ok(SpecPreview {
        before: yaml(change.before)?,
        after: yaml(change.after)?,
    })
}
