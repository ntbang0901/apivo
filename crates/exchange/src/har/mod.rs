//! HAR 1.2: traffic captured by a browser or proxy into a collection.

mod entry;
mod post;
mod response;

use s1post_store::{CollectionDoc, FolderDoc, Tree};
use serde_json::Value;

use crate::{
    Beside, Bundle, Chosen, Format, OptionKind, OptionSpec, Source, Unreadable,
    foreign::{self, field_of, list_of},
    text::top_keys,
};

const API_ONLY: &str = "apiOnly";
const GROUP_BY: &str = "groupBy";
const RESPONSES: &str = "responses";

const OPTIONS: &[OptionSpec] = &[
    OptionSpec {
        id: API_ONLY,
        kind: OptionKind::Toggle { default: true },
    },
    OptionSpec {
        id: GROUP_BY,
        kind: OptionKind::Choice {
            default: "host",
            values: &["host", "page"],
        },
    },
    OptionSpec {
        id: RESPONSES,
        kind: OptionKind::Toggle { default: true },
    },
];

pub struct Har;

impl Format for Har {
    fn id(&self) -> &'static str {
        "har"
    }

    fn name(&self) -> &'static str {
        "HAR"
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn recognizes(&self, source: &Source) -> bool {
        if source.name.to_ascii_lowercase().ends_with(".har") {
            return true;
        }
        let head = source.head();
        top_keys(&head) == ["log"] && (head.contains("\"entries\"") || head.contains("\"creator\""))
    }

    fn read(
        &self,
        source: &Source,
        options: &Chosen,
        beside: &dyn Beside,
    ) -> Result<Bundle, Unreadable> {
        let file = foreign::json(source.bytes)?;
        let log = file.get("log").filter(|log| log.get("entries").is_some());
        let log = log.ok_or_else(|| Unreadable::new("a HAR file must have log.entries"))?;
        let mut bundle = Bundle::default();
        let groups = gather(log, options, &mut bundle);
        let children = match &groups[..] {
            [(_, only)] => only.clone(),
            _ => groups
                .into_iter()
                .map(|(name, requests)| {
                    let folder = FolderDoc {
                        name,
                        ..FolderDoc::default()
                    };
                    foreign::folder(folder, requests)
                })
                .collect(),
        };
        let name = source
            .name
            .rsplit_once('.')
            .map_or(source.name, |(stem, _)| stem);
        let mut tree = foreign::collection(
            CollectionDoc {
                name: match name {
                    "" => "HAR".to_owned(),
                    name => name.to_owned(),
                },
                ..CollectionDoc::default()
            },
            children,
        );
        foreign::hide_secrets(&mut tree, beside, &mut bundle);
        bundle.collections.push(tree);
        foreign::unique_notes(&mut bundle);
        Ok(bundle)
    }
}

/// Requests grouped, in the order the groups are first met.
fn gather(log: &Value, options: &Chosen, bundle: &mut Bundle) -> Vec<(String, Vec<Tree>)> {
    let pages: Vec<(String, String)> = list_of(log, "pages")
        .iter()
        .map(|page| (field_of(page, "id"), field_of(page, "title")))
        .collect();
    let by_page = options.choice(GROUP_BY) == "page";
    let mut groups: Vec<(String, Vec<Tree>)> = vec![];
    let mut seen = std::collections::HashSet::new();
    let (mut statics, mut repeated, mut broken) = (0_usize, 0_usize, 0_usize);
    let mut others = 0_usize;
    for raw in list_of(log, "entries") {
        let Some(request) = raw.get("request") else {
            broken += 1;
            continue;
        };
        let url = field_of(request, "url");
        if url.is_empty() {
            broken += 1;
            continue;
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            others += 1;
            continue;
        }
        if options.toggle(API_ONLY) && entry::is_static(raw, &url) {
            statics += 1;
            continue;
        }
        let (mut doc, lost) = entry::request(request, &url);
        if !seen.insert(entry::identity(&doc)) {
            repeated += 1;
            continue;
        }
        let group = match by_page {
            true => {
                let id = field_of(raw, "pageref");
                let title = pages.iter().find(|(known, _)| *known == id);
                let mut title = match title.map(|(_, title)| title.as_str()) {
                    Some("") | None if id.is_empty() => "No page".to_owned(),
                    Some("") | None => id,
                    Some(title) => title.to_owned(),
                };
                // Browsers use the page address as the page name, and folder names become file names.
                foreign::mask_address(&mut title);
                title
            }
            false => entry::host(&url),
        };
        let place = foreign::place(&group, &doc.name);
        if let Some(lost) = lost {
            bundle.note(&place, lost);
        }
        if options.toggle(RESPONSES)
            && let Some(response) = raw.get("response")
            && let Some(example) = response::example(response)
        {
            if example.response.cut {
                bundle.note(
                    &place,
                    "the response body is larger than 1 MB, so the example only keeps the beginning",
                );
            }
            doc.examples.push(example);
        }
        let tree = foreign::request(doc);
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, list)) => list.push(tree),
            None => groups.push((group, vec![tree])),
        }
    }
    for (count, text) in [
        (
            statics,
            "static assets (images, CSS, fonts, scripts) and browser preflight calls were skipped, turn off “API calls only” to include them",
        ),
        (repeated, "calls identical to an earlier one were merged"),
        (broken, "entries without an address were skipped"),
        (
            others,
            "entries that are not HTTP (WebSocket, data:, blob:, extension addresses) were skipped",
        ),
    ] {
        if count > 0 {
            bundle.note("", format!("{text}: {count}"));
        }
    }
    groups
}

#[cfg(test)]
mod tests;
