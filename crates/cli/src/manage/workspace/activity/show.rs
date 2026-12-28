//! Filters and prints history: a table for people, Markdown to paste, JSON for programs.

use anyhow::Result;
use serde_json::{Value, json};
use time::{
    OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339, macros::format_description,
};

use super::{Change, Item, Wanted, recent};
use crate::{
    args::ElementKind,
    manage::{
        find,
        out::{Out, table},
        space::Space,
    },
};

const VERBS: [(&str, &str); 7] = [
    ("created", "added"),
    ("edited", "edited"),
    ("removed", "deleted"),
    ("moved", "moved"),
    ("restored", "restored"),
    ("imported", "imported"),
    ("synced", "synced"),
];

fn verb(action: &str) -> &'static str {
    let found = VERBS.iter().find(|(key, _)| *key == action);
    found.map_or("edited", |(_, verb)| verb)
}

fn name_of(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::Collection => "collection",
        ElementKind::Folder => "folder",
        ElementKind::Request => "request",
        ElementKind::Websocket => "websocket",
        ElementKind::Grpc => "grpc",
        ElementKind::Environment => "environment",
        ElementKind::Dataset => "dataset",
        ElementKind::Mock => "mock",
    }
}

impl Change {
    fn time(&self, offset: UtcOffset, date_only: bool) -> String {
        let short = format_description!("[year]-[month]-[day] [hour]:[minute]");
        let day = format_description!("[year]-[month]-[day]");
        let at = OffsetDateTime::from_unix_timestamp(self.at / 1000).ok();
        at.and_then(|at| {
            let at = at.to_offset(offset);
            match date_only {
                true => at.format(day).ok(),
                false => at.format(short).ok(),
            }
        })
        .unwrap_or_default()
    }

    /// Item counts per action, in the usual reading order.
    fn counts(&self) -> Vec<(&'static str, usize)> {
        let count = |key: &str| self.items.iter().filter(|item| item.action == key).count();
        let all = VERBS.iter().map(|(key, _)| (*key, count(key)));
        all.filter(|(_, count)| *count > 0).collect()
    }

    pub fn view(&self) -> Value {
        let at = OffsetDateTime::from_unix_timestamp(self.at / 1000).ok();
        json!({
            "at": at.and_then(|at| at.format(&Rfc3339).ok()),
            "author": self.author,
            "title": self.title,
            "items": self
                .items
                .iter()
                .map(|item| json!({"name": item.name, "action": item.action, "type": item.kind}))
                .collect::<Vec<_>>(),
        })
    }

    fn short_view(&self) -> Value {
        let mut view = self.view();
        if let Value::Object(all) = &mut view {
            all.remove("items");
            let counts = self.counts().into_iter();
            let counts: serde_json::Map<String, Value> = counts
                .map(|(key, count)| (key.to_owned(), count.into()))
                .collect();
            all.insert("counts".to_owned(), counts.into());
        }
        view
    }

    fn summary(&self) -> String {
        let counts = self.counts().into_iter();
        let counts: Vec<_> = counts
            .map(|(key, count)| format!("{} {count}", verb(key)))
            .collect();
        counts.join(", ")
    }

    fn who(&self) -> &str {
        self.author.as_deref().unwrap_or("this machine")
    }

    pub fn row(&self, offset: UtcOffset) -> Vec<String> {
        let items = self.items.iter();
        let mut items: Vec<String> = items
            .map(|item| format!("{} {}", verb(item.action), item.name))
            .collect();
        if items.len() > 3 {
            let more = items.len() - 3;
            items.truncate(3);
            items.push(format!("and {more} more"));
        }
        vec![
            self.time(offset, false),
            self.who().to_owned(),
            self.title.clone().unwrap_or_default(),
            items.join(", "),
        ]
    }
}

/// Days are headings; under each, one line per change.
fn markdown(all: &[Change], brief: bool, offset: UtcOffset) -> String {
    let mut text = String::new();
    let mut day = String::new();
    for change in all {
        let today = change.time(offset, true);
        if today != day {
            let gap = if day.is_empty() { "" } else { "\n" };
            text += &format!("{gap}## {today}\n\n");
            day = today;
        }
        let what = match brief {
            true => change.summary(),
            false => {
                let one = |item: &Item| {
                    let kind = item.kind.as_str();
                    let gap = if kind.is_empty() { "" } else { " " };
                    // A ` in a name would cut the code span short.
                    let name = item.name.replace('`', "'");
                    format!("{}{gap}{kind} `{name}`", verb(item.action))
                };
                change.items.iter().map(one).collect::<Vec<_>>().join(", ")
            }
        };
        let title = change.title.as_deref();
        let title = title.map_or_else(String::new, |title| format!(" \"{title}\""));
        let _ = std::fmt::Write::write_fmt(
            &mut text,
            format_args!("- {}{title}: {what}\n", change.who()),
        );
    }
    text.trim_end().to_owned()
}

pub fn run(space: &Space, wanted: &Wanted, out: &Out, offset: UtcOffset) -> Result<()> {
    let contributor = wanted.contributor.as_deref().map(find::folded);
    let narrowed = contributor.is_some() || !wanted.kinds.is_empty();
    // Filter before truncating, or what is sought may fall outside the newest entries.
    let mut all = recent(space, if narrowed { usize::MAX } else { wanted.limit })?;
    if let Some(contributor) = contributor {
        all.retain(|change| {
            let author = change.author.as_deref();
            author.is_some_and(|author| find::folded(author).contains(&contributor))
        });
    }
    if !wanted.kinds.is_empty() {
        let kinds: Vec<_> = wanted.kinds.iter().copied().map(name_of).collect();
        for change in &mut all {
            change
                .items
                .retain(|item| kinds.contains(&item.kind.as_str()));
        }
        all.retain(|change| !change.items.is_empty());
    }
    all.truncate(wanted.limit);
    let json = all.iter().map(|change| match wanted.brief {
        true => change.short_view(),
        false => change.view(),
    });
    let json: Vec<Value> = json.collect();
    out.emit(&Value::from(json), || {
        if all.is_empty() {
            return "No changes recorded yet".to_owned();
        }
        if wanted.markdown {
            return markdown(&all, wanted.brief, offset);
        }
        let rows = all.iter().map(|change| {
            let mut row = change.row(offset);
            if wanted.brief {
                row[3] = change.summary();
            }
            row
        });
        table(&rows.collect::<Vec<_>>())
    })
}
