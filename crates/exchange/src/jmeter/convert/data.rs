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
        self.files.push(DataFile { path, text: csv });
    }
}
