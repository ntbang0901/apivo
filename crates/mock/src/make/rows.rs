//! Each CSV or JSON table becomes one kind of data with create, read, update and delete.

use s1post_model::parse_csv_text;
use serde_json::{Map, Value};

use super::{
    Route, Script, js,
    stateful::{self, Id},
};

/// This many first rows become the initial records.
pub(super) const SEEDS: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub name: String,
    pub rows: Vec<Map<String, Value>>,
}

/// Reads a CSV or JSON file into a table.
pub fn table(name: &str, bytes: &[u8], is_json: bool) -> Result<Table, String> {
    let refuse = |why: &str| format!("could not generate a mock from “{name}”: {why}");
    let rows = if is_json {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let value: Value = serde_json::from_slice(bytes)
            .map_err(|error| refuse(&format!("the JSON is broken ({error})")))?;
        let list = match value {
            Value::Array(list) => Some(list),
            Value::Object(fields) => {
                let mut lists = fields.into_iter().filter_map(|(_, one)| match one {
                    Value::Array(list) => Some(list),
                    _ => None,
                });
                lists.next().filter(|_| lists.next().is_none())
            }
            _ => None,
        };
        let shape =
            "an array of objects, or an object with exactly one array of objects, is expected";
        list.ok_or_else(|| refuse(shape))?
            .into_iter()
            .map(|one| match one {
                Value::Object(fields) => Ok(fields),
                _ => Err(refuse(shape)),
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        let rows = parse_csv_text(bytes).map_err(|error| refuse(&error.to_string()))?;
        let rows = rows.into_iter().map(|row| {
            let cells = row.values.into_iter();
            cells.map(|one| (one.key, one.value)).collect()
        });
        rows.collect()
    };
    if rows.is_empty() {
        return Err(refuse("the file has no data rows"));
    }
    Ok(Table {
        name: name.to_owned(),
        rows,
    })
}

fn slug(name: &str) -> String {
    let words = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|one| !one.is_empty());
    let slug = words.collect::<Vec<_>>().join("-").to_lowercase();
    if slug.is_empty() { "data".into() } else { slug }
}

pub(super) fn script(tables: &[Table]) -> Script {
    let mut script = Script::default();
    let mut taken = vec![];
    for one in tables {
        let slug = slug(&one.name);
        let name = stateful::free_name(&mut taken, &[&slug]);
        let mut seed: Vec<Value> = one
            .rows
            .iter()
            .take(SEEDS)
            .cloned()
            .map(Value::Object)
            .collect();
        let ids: Vec<&Value> = seed.iter().filter_map(|row| row.get("id")).collect();
        let is_digits = |id: &&Value| id.as_str().is_some_and(|text| text.parse::<u64>().is_ok());
        let kind = if ids.first().is_none_or(|id| id.is_number()) {
            Id::Number
        } else if ids.iter().all(is_digits) {
            Id::Digits
        } else {
            Id::Uuid
        };
        for (index, row) in seed.iter_mut().enumerate() {
            stateful::number_record(row, "id", kind, index);
        }
        let mut lines = vec![format!(
            "const {name} = rest.resource({}, {{",
            js::text(&name)
        )];
        if kind == Id::Uuid {
            lines.push("  numeric: false,".into());
        }
        lines.push(format!("  seed: {},", js::literal(&Value::Array(seed), 2)));
        lines.push("});".into());
        script.declarations.push(lines.join("\n"));
        let (all, item) = (format!("/{slug}"), format!("/{slug}/:id"));
        for (method, path, call) in [
            ("GET", &all, "list()"),
            ("POST", &all, "create()"),
            ("GET", &item, "read()"),
            ("PUT", &item, "update()"),
            ("PATCH", &item, "update({ partial: true })"),
            ("DELETE", &item, "remove()"),
        ] {
            script.routes.push(Route {
                method: method.to_owned(),
                path: path.clone(),
                handler: format!("{name}.{call}"),
            });
        }
    }
    script
}
