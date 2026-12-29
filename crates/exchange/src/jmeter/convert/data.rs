//! CSV Data Set into a data file in the workspace and a run that reads it.

use s1post_store::RunConfig;

use super::Converter;
use crate::{
    DataFile,
    jmeter::plan::{Node, prop},
    legacy::table::{Table, data_path, split},
};

impl Converter<'_> {
    /// CSV Data Set: a readable file next to the test plan is copied into the workspace with a header row.
    pub(super) fn csv(&mut self, node: &Node, owner: &str) {
        let element = node.element;
        let written = prop(element, "filename");
        let written = written.trim();
        let file = written
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_owned();
        let names: Vec<String> = prop(element, "variableNames")
            .split(',')
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect();
        let delimiter = match prop(element, "delimiter").as_str() {
            "\\t" => '\t',
            text => text.chars().next().unwrap_or(','),
        };
        let columns = if names.is_empty() {
            "the columns named in the first line of the file".to_owned()
        } else {
            format!("columns {}", names.join(", "))
        };
        let read = (!file.is_empty() && !file.contains("${"))
            .then(|| self.beside.read(&file).ok())
            .flatten();
        let Some(bytes) = read else {
            let header = if names.is_empty() {
                String::new()
            } else {
                format!(". The file needs this first line: {}", names.join(","))
            };
            self.note_here(format!(
                "CSV Data Set reads file {written}: pick this file when running the collection ({columns}){header}"
            ));
            return;
        };
        let text = crate::decode(&bytes).into_owned();
        let mut lines = text.lines().filter(|line| !line.is_empty());
        let skips_first = prop(element, "ignoreFirstLine") == "true";
        let header = match (names.is_empty(), skips_first) {
            (true, _) => lines
                .next()
                .map(|line| split(line, delimiter))
                .unwrap_or_default(),
            (false, true) => {
                lines.next();
                names
            }
            (false, false) => names,
        };
        let rows = lines.map(|line| split(line, delimiter)).collect();
        let table = Table::new(header, Ok(rows));
        let Some(csv) = table.csv() else {
            let reason = table.rows.err().unwrap_or_default();
            self.note_here(format!("CSV Data Set reads file {file}: {reason}"));
            return;
        };
        let path = data_path(file.trim_end_matches(".csv"), &self.files);
        self.note_here(format!(
            "the data of {file} was copied to {path}. To run with it, choose \"Data {file}\" under \"Saved configurations\""
        ));
        if !table.hidden.is_empty() {
            table.declare_hidden(&mut self.variables);
            self.note_here(table.hidden_note());
        }
        self.runs.push(RunConfig {
            name: format!("Data {file}"),
            // Placed at Test Plan level it serves the whole collection.
            items: vec![owner.to_owned()],
            data: path.clone(),
            ..RunConfig::default()
        });
        self.sources.push(Rows {
            path: path.clone(),
            table,
            stops: prop(element, "recycle").trim() == "false",
        });
        self.files.push(DataFile { path, text: csv });
    }

    /// The runner reuses the last row when there are more iterations than rows. JMeter starts over, or stops.
    pub(super) fn fit_runs_to_data(&mut self) {
        let mut notes = vec![];
        for run in &mut self.runs {
            let source = self.sources.iter().find(|one| one.path == run.data);
            let (Some(source), Some(wanted)) = (source, run.iterations) else {
                continue;
            };
            let Ok(rows) = &source.table.rows else {
                continue;
            };
            let (path, count) = (&source.path, rows.len());
            if count == 0 || wanted as usize <= count {
                continue;
            }
            if source.stops {
                run.iterations = Some(count as u32);
                notes.push(format!(
                    "{path} has fewer rows ({count}) than iterations and JMeter stops when they run out, so the suggested run has iterations: {count}"
                ));
                continue;
            }
            // The original file stays for runs of one row per iteration; the repeated copy belongs to this run only.
            let repeated = Table {
                columns: source.table.columns.clone(),
                rows: Ok(rows
                    .iter()
                    .cycle()
                    .take(wanted.min(MOST_ROWS) as usize)
                    .cloned()
                    .collect()),
                hidden: vec![],
            };
            match repeated.csv().filter(|_| wanted <= MOST_ROWS) {
                Some(text) => {
                    let stem = path.trim_start_matches("data/").trim_end_matches(".csv");
                    let copy = data_path(&format!("{stem}-{wanted}-iterations"), &self.files);
                    notes.push(format!(
                        "{path} has fewer rows ({count}) than iterations ({wanted}): the suggested run reads {copy}, which repeats the rows the way JMeter starts over"
                    ));
                    run.data.clone_from(&copy);
                    self.files.push(DataFile { path: copy, text });
                }
                None => notes.push(format!(
                    "{path} has fewer rows ({count}) than iterations ({wanted}): from iteration {} the app reuses the last row, while JMeter starts over",
                    count + 1
                )),
            }
        }
        for note in notes {
            self.notes.push((String::new(), note));
        }
    }
}

/// Beyond this do not repeat rows, or the data file bloats.
const MOST_ROWS: u32 = 10_000;

/// A copied data file, to match against the iteration count of the run reading it.
pub struct Rows {
    path: String,
    table: Table,
    /// With `recycle` off JMeter does not start over when the rows run out.
    stops: bool,
}
