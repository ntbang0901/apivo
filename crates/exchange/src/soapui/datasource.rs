//! Data Source thành file CSV đi kèm, để chạy mỗi dòng một vòng.

use crate::{Beside, looks_secret, xml::Element};

pub struct Table {
    pub columns: Vec<String>,
    /// Lý do không lấy được dữ liệu, cho người dùng.
    pub rows: Result<Vec<Vec<String>>, String>,
    /// Cột mật khẩu hay token, để trống vì file này nằm trong workspace.
    pub hidden: Vec<String>,
}

/// `config` của một bước `datasource`.
pub fn read(config: &Element, beside: &dyn Beside) -> Table {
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
        ("file", Some(configuration)) => file(configuration, columns.len(), beside),
        (_, _) => Err(match kind {
            "" => "data source này không ghi loại".to_owned(),
            kind => format!("data source loại {kind} chưa đọc được"),
        }),
    };
    let mut table = Table {
        columns,
        rows,
        hidden: vec![],
    };
    table.hide_secrets();
    table
}

impl Table {
    fn hide_secrets(&mut self) {
        let Ok(rows) = &mut self.rows else {
            return;
        };
        for (index, name) in self.columns.iter().enumerate() {
            if !looks_secret(name, "") {
                continue;
            }
            self.hidden.push(name.clone());
            for row in &mut *rows {
                if let Some(cell) = row.get_mut(index) {
                    cell.clear();
                }
            }
        }
    }

    /// Dòng đầu là tên cột, đúng như app đọc file dữ liệu.
    pub fn csv(&self) -> Option<String> {
        let rows = self.rows.as_ref().ok()?;
        let line = |cells: &[String]| {
            let quoted: Vec<String> = cells.iter().map(|cell| quote(cell)).collect();
            quoted.join(",") + "\n"
        };
        let mut text = line(&self.columns);
        for row in rows {
            let mut cells = row.clone();
            cells.resize(self.columns.len(), String::new());
            text += &line(&cells);
        }
        Some(text)
    }
}

fn quote(cell: &str) -> String {
    if cell.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_owned()
    }
}

/// Bảng ghi theo dòng (`<row><cell>`) hoặc theo cột (`<property><value>`).
fn grid(configuration: &Element, columns: &[String]) -> Result<Vec<Vec<String>>, String> {
    let is_cell = |one: &&Element| matches!(one.name.as_str(), "cell" | "value" | "data");
    let all = configuration.descendants();
    let rows: Vec<Vec<String>> = all
        .iter()
        .filter(|one| one.name == "row")
        .map(|row| row.elements().filter(is_cell).map(Element::text).collect())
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
        return Err("app không đọc được bảng dữ liệu của data source này".into());
    }
    Ok((0..count)
        .map(|row| {
            by_column
                .iter()
                .map(|column| column.get(row).cloned().unwrap_or_default())
                .collect()
        })
        .collect())
}

/// File chữ ngăn bằng dấu phẩy, không có dòng tiêu đề. Đường dẫn trong project là của máy người tạo,
/// nên chỉ tìm file cùng tên nằm cạnh project.
fn file(
    configuration: &Element,
    columns: usize,
    beside: &dyn Beside,
) -> Result<Vec<Vec<String>>, String> {
    let path = configuration.child_text("file");
    let name = path.trim().rsplit(['/', '\\']).next().unwrap_or_default();
    if name.is_empty() {
        return Err("data source không ghi tên file".into());
    }
    let bytes = beside.read(name).map_err(|_| {
        format!("không thấy file {name} cạnh project. Đổi nó thành CSV có dòng tiêu đề rồi chọn khi chạy")
    })?;
    let separator = configuration.child_text("separator");
    let separator = separator.trim().chars().next().unwrap_or(',');
    let rows: Vec<Vec<String>> = crate::decode(&bytes)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| split(line, separator))
        .collect();
    match rows.iter().any(|row| row.len() >= columns.min(1)) {
        true => Ok(rows),
        false => Err(format!("file {name} không có dòng dữ liệu nào")),
    }
}

/// Tách một dòng CSV, có hiểu dấu nháy kép.
pub fn split(line: &str, separator: char) -> Vec<String> {
    let mut cells = vec![String::new()];
    let mut quoted = false;
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        let Some(cell) = cells.last_mut() else { break };
        match letter {
            '"' if quoted && letters.peek() == Some(&'"') => {
                cell.push('"');
                letters.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            letter if letter == separator && !quoted => cells.push(String::new()),
            letter => cell.push(letter),
        }
    }
    cells
}
