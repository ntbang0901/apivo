//! `{{dataset name}}`, `{{source name}}` and `{{view name}}` resolve to their IDs.

use std::collections::HashMap;

use s1post_store::DatasetDoc;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NameKind {
    Dataset,
    Source,
    View,
}

/// A replaceable name. Names repeated within one kind are all left unreplaceable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "DatasetName")]
pub struct Named {
    /// The text written between `{{ }}`.
    pub name: String,
    pub id: String,
    pub kind: NameKind,
    /// Name and ID of the dataset that holds it.
    pub dataset: String,
    pub dataset_id: String,
}

/// Bare names, and source or view names qualified by the dataset name. On a clash a dataset beats a source, and a source
/// beats a view.
pub fn names<'a>(datasets: impl IntoIterator<Item = (&'a str, &'a DatasetDoc)>) -> Vec<Named> {
    let mut found: HashMap<String, Vec<Named>> = HashMap::new();
    for (dataset_id, doc) in datasets {
        let mut add = |name: String, id: &str, kind| {
            found.entry(name.clone()).or_default().push(Named {
                name,
                id: id.to_owned(),
                kind,
                dataset: doc.name.clone(),
                dataset_id: dataset_id.to_owned(),
            });
        };
        add(doc.name.clone(), dataset_id, NameKind::Dataset);
        let sources = doc.sources.iter();
        let sources = sources.map(|part| (&part.name, &part.id, NameKind::Source));
        let views = doc.views.iter();
        let views = views.map(|part| (&part.name, &part.id, NameKind::View));
        for (name, id, kind) in sources.chain(views) {
            add(name.clone(), id, kind);
            add(format!("{}/{name}", doc.name), id, kind);
        }
    }
    let mut kept: Vec<Named> = found
        .into_values()
        .filter_map(|mut same| {
            same.sort_by_key(|one| one.kind);
            let first = same.first()?.kind;
            let alone = same.iter().filter(|one| one.kind == first).count() == 1;
            alone.then(|| same.swap_remove(0))
        })
        .filter(|one| !one.name.is_empty())
        .collect();
    kept.sort_by(|one, other| (one.kind, &one.name).cmp(&(other.kind, &other.name)));
    kept
}

/// The engine's lookup table.
pub fn ids(names: Vec<Named>) -> HashMap<String, String> {
    names.into_iter().map(|one| (one.name, one.id)).collect()
}

#[cfg(test)]
mod tests {
    use s1post_store::{SourceDoc, ViewDoc};

    use super::*;

    fn dataset(name: &str, sources: &[&str], views: &[&str]) -> DatasetDoc {
        let source = |part: &&str| SourceDoc {
            id: format!("{name}-s-{part}"),
            name: (*part).to_owned(),
            ..SourceDoc::default()
        };
        let view = |part: &&str| ViewDoc {
            id: format!("{name}-v-{part}"),
            name: (*part).to_owned(),
            ..ViewDoc::default()
        };
        DatasetDoc {
            name: name.to_owned(),
            sources: sources.iter().map(source).collect(),
            views: views.iter().map(view).collect(),
            ..DatasetDoc::default()
        }
    }

    #[test]
    fn a_name_two_of_a_kind_share_needs_the_dataset_in_front() {
        let one = dataset("Bắc", &["khach"], &["giỏi", "khach"]);
        let two = dataset("Nam", &["khach"], &["Bắc"]);
        let table = ids(names([("d1", &one), ("d2", &two)]));
        let id = |name: &str| table.get(name).map(String::as_str);
        assert_eq!(id("Bắc"), Some("d1"), "a dataset beats a view");
        assert_eq!(id("khach"), None, "two sources share the name");
        assert_eq!(
            id("Bắc/khach"),
            Some("Bắc-s-khach"),
            "a source beats a view"
        );
        assert_eq!(id("Nam/khach"), Some("Nam-s-khach"));
        assert_eq!(id("giỏi"), Some("Bắc-v-giỏi"));
    }
}
