//! CSV Data Set thành file dữ liệu trong workspace và cách chạy đọc file đó.

use s1post_store::RunConfig;

use super::Converter;
use crate::{
    DataFile,
    jmeter::plan::{Node, prop},
    legacy::table::{Table, data_path, split},
};

impl Converter<'_> {
    /// CSV Data Set: đọc được file cạnh test plan thì chép vào workspace kèm dòng tiêu đề.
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
            "cột ghi ở dòng đầu của file".to_owned()
        } else {
            format!("các cột {}", names.join(", "))
        };
        let read = (!file.is_empty() && !file.contains("${"))
            .then(|| self.beside.read(&file).ok())
            .flatten();
        let Some(bytes) = read else {
            let header = if names.is_empty() {
                String::new()
            } else {
                format!(". File cần có dòng đầu là {}", names.join(","))
            };
            self.note_here(format!(
                "CSV Data Set đọc file {written}: chọn file này khi chạy collection ({columns}){header}"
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
            self.note_here(format!("CSV Data Set đọc file {file}: {reason}"));
            return;
        };
        let path = data_path(file.trim_end_matches(".csv"), &self.files);
        self.note_here(format!(
            "dữ liệu của {file} được chép vào {path}. Để chạy với dữ liệu đó, chọn \"Dữ liệu {file}\" trong \"Cách chạy đã lưu\""
        ));
        if !table.hidden.is_empty() {
            table.declare_hidden(&mut self.variables);
            self.note_here(table.hidden_note());
        }
        self.runs.push(RunConfig {
            name: format!("Dữ liệu {file}"),
            // Đặt ở cấp Test Plan thì dùng cho cả collection.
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

    /// Runner dùng lại dòng cuối khi số vòng nhiều hơn số dòng. JMeter thì quay lại từ đầu, hoặc dừng.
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
                    "{path} có {count} dòng và JMeter dừng khi hết, nên cách chạy gợi ý chỉ chạy {count} vòng"
                ));
                continue;
            }
            // File gốc giữ nguyên cho đợt chạy mỗi dòng một vòng; bản lặp lại là của riêng cách chạy này.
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
                    let copy = data_path(&format!("{stem}-{wanted}-vong"), &self.files);
                    notes.push(format!(
                        "{path} có {count} dòng, ít hơn {wanted} vòng: cách chạy gợi ý đọc {copy}, chép lặp các dòng cho đủ như JMeter quay lại từ đầu"
                    ));
                    run.data.clone_from(&copy);
                    self.files.push(DataFile { path: copy, text });
                }
                None => notes.push(format!(
                    "{path} có {count} dòng, ít hơn {wanted} vòng: từ vòng {} app dùng lại dòng cuối, còn JMeter quay lại từ đầu",
                    count + 1
                )),
            }
        }
        for note in notes {
            self.notes.push((String::new(), note));
        }
    }
}

/// Nhiều hơn số này thì không chép lặp, để file dữ liệu không phình ra.
const MOST_ROWS: u32 = 10_000;

/// Một file dữ liệu đã chép, để khớp với số vòng của cách chạy đọc nó.
pub struct Rows {
    path: String,
    table: Table,
    /// `recycle` tắt: hết dòng thì JMeter không quay lại từ đầu.
    stops: bool,
}
