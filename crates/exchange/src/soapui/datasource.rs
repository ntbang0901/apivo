//! Data Sources into companion CSV files, to run one iteration per row.

mod generator;
mod xlsx;

use crate::{
    Beside,
    legacy::table::{Table, split},
    xml::{self, Element},
};

#[cfg(test)]
mod tests;

/// Memory for the cells of one table. A few KB of source can repeat one long text in every cell.
const MOST: usize = 64 * 1024 * 1024;

/// What is left of [`MOST`].
struct Room(usize);

impl Room {
    fn new() -> Self {
        Self(MOST)
    }

    fn spend(&mut self, bytes: usize) -> Result<(), String> {
        let left = self.0.checked_sub(bytes);
        self.0 = left.ok_or("this data source has too much data")?;
        Ok(())
    }

    fn keep(&mut self, cell: &str) -> Result<String, String> {
        self.spend(cell.len() + size_of::<String>())?;
        Ok(cell.to_owned())
    }
}

/// The `config` of a `datasource` step. `resolve` replaces `${…}` in file names, sheets and cells.
pub fn read(config: &Element, beside: &dyn Beside, resolve: &dyn Fn(&str) -> String) -> Table {
    let mut columns: Vec<String> = config
        .children_named("property")
        .map(|one| one.text().trim().to_owned())
        .collect();
    if let Some(listed) = config.child("properties") {
        columns.extend(listed.elements().map(|one| match one.child("name") {
            Some(name) => name.text().trim().to_owned(),
            None => one.text().trim().to_owned(),
        }));
    }
    columns.retain(|name| !name.is_empty());
    let source = config.child("dataSource");
    let kind = source.map_or("", |one| one.value("type"));
    let configuration = source.and_then(|one| one.child("configuration"));
    let rows = match (kind.to_ascii_lowercase().as_str(), configuration) {
        ("grid", Some(configuration)) => grid(configuration, &columns),
        ("file", Some(configuration)) => file(configuration, beside, resolve),
        ("excel", Some(configuration)) => excel(configuration, columns.len(), beside, resolve),
        ("data generator", Some(configuration)) => generator::read(configuration, &columns),
        (lower, configuration) => Err(unread(kind, lower, configuration)),
    };
    Table::new(columns, rows)
}

/// Values of this data source that the app generated.
pub fn is_generated(config: &Element) -> bool {
    let source = config.child("dataSource");
    source.is_some_and(|one| one.value("type").eq_ignore_ascii_case("data generator"))
}

/// Kinds whose data only exists while ReadyAPI runs: say where it comes from so the user can export it.
fn unread(kind: &str, lower: &str, configuration: Option<&Element>) -> String {
    let written = |name: &str| {
        let found = configuration.and_then(|one| one.child(name));
        found.map_or_else(String::new, |one| one.text().trim().to_owned())
    };
    match lower {
        "" => "this data source does not state its type".to_owned(),
        "jdbc" | "data connection" => {
            "this data source takes its data from a database. Run its query and export the result"
                .into()
        }
        "xml" | "json" => match written("sourceStep").as_str() {
            "" => format!(
                "a data source of type {kind} takes data at run time, which the app cannot do yet"
            ),
            step => format!(
                "a data source of type {kind} takes data from the response of step \"{step}\", which the app cannot do yet"
            ),
        },
        _ => format!("data source type {kind} cannot be read yet"),
    }
}

/// A table written by rows (`<row>`) or by columns (`<property><value>`).
fn grid(configuration: &Element, columns: &[String]) -> Result<Vec<Vec<String>>, String> {
    let is_cell = |one: &&Element| matches!(one.name.as_str(), "cell" | "value" | "data");
    let all = configuration.descendants();
    let rows: Vec<Vec<String>> = all
        .iter()
        .filter(|one| one.name == "row")
        .map(|row| match row.elements().next() {
            Some(_) => row.elements().filter(is_cell).map(Element::text).collect(),
            None => entries(&row.text()),
        })
        .collect();
    if !rows.is_empty() {
        return Ok(rows);
    }
    let by_column: Vec<Vec<String>> = columns
        .iter()
        .map(|name| {
            let column = all
                .iter()
                .find(|one| one.value("name") == name || one.child_text("name").trim() == name);
            column
                .map(|column| {
                    column
                        .elements()
                        .filter(is_cell)
                        .map(Element::text)
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    let count = by_column.iter().map(Vec::len).max().unwrap_or(0);
    if count == 0 {
        return Err("the app cannot read the data table of this data source".into());
    }
    let mut room = Room::new();
    (0..count)
        .map(|row| {
            by_column
                .iter()
                .map(|column| room.keep(column.get(row).map_or("", String::as_str)))
                .collect()
        })
        .collect()
}

/// A ReadyAPI row is XML text: `con:entry` elements, one per cell.
fn entries(row: &str) -> Vec<String> {
    let inside = format!("<row xmlns:con=\"con\">{}</row>", row.trim());
    let Ok(document) = xml::parse(inside.as_bytes()) else {
        return vec![row.to_owned()];
    };
    let found: Vec<String> = document
        .root
        .descendants()
        .into_iter()
        .filter(|one| one.name == "entry")
        .map(Element::text)
        .collect();
    match found.is_empty() {
        true => vec![row.to_owned()],
        false => found,
    }
}

/// Paths in a project belong to the author's machine, so only look for a file of the same name next to the project.
fn near(written: &str, beside: &dyn Beside) -> Result<(String, Vec<u8>), String> {
    let name = written
        .trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default();
    if name.is_empty() {
        return Err("the data source does not name a file".into());
    }
    let bytes = beside.read(name).map_err(|_| {
        format!("file {name} not found next to the project. Turn it into a CSV with a header row and pick it when running")
    })?;
    Ok((name.to_owned(), bytes))
}

/// A comma-separated text file with no header row.
fn file(
    configuration: &Element,
    beside: &dyn Beside,
    resolve: &dyn Fn(&str) -> String,
) -> Result<Vec<Vec<String>>, String> {
    let text = |key: &str| configuration.child_text(key).trim().to_owned();
    // Open-source SoapUI writes `file`, ReadyAPI writes `fileName`.
    let written = match text("fileName") {
        written if written.is_empty() => text("file"),
        written => written,
    };
    let (name, bytes) = near(&resolve(&written), beside)?;
    let content = match encoding_rs::Encoding::for_label(text("charset").as_bytes()) {
        Some(charset) => charset.decode(&bytes).0,
        None => crate::decode(&bytes),
    };
    let separator = text("separator").chars().next().unwrap_or(',');
    let (quoted, trim) = (text("quotedValues") != "false", text("trim") == "true");
    let rows: Vec<Vec<String>> = content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let cells = match quoted {
                true => split(line, separator),
                false => line.split(separator).map(str::to_owned).collect(),
            };
            match trim {
                true => cells.iter().map(|cell| cell.trim().to_owned()).collect(),
                false => cells,
            }
        })
        .collect();
    match rows.is_empty() {
        true => Err(format!("file {name} has no data rows")),
        false => Ok(rows),
    }
}

/// Spreadsheets: read from the first recorded cell (`A2`), as wide as the number of properties.
fn excel(
    configuration: &Element,
    width: usize,
    beside: &dyn Beside,
    resolve: &dyn Fn(&str) -> String,
) -> Result<Vec<Vec<String>>, String> {
    let text = |key: &str| resolve(configuration.child_text(key).trim());
    let written = text("file");
    if written.to_ascii_lowercase().ends_with(".xls") {
        return Err(
            "this data source reads an old Excel file (.xls). Save it as .xlsx next to the project and import \
            again, or turn it into CSV"
                .into(),
        );
    }
    let (name, bytes) = near(&written, beside)?;
    let rows = xlsx::read(&bytes, &text("worksheet"), &text("cell"), width)
        .map_err(|why| format!("could not read file {name}: {why}"))?;
    match rows.is_empty() {
        true => Err(format!("file {name} has no data rows")),
        false => Ok(rows),
    }
}
