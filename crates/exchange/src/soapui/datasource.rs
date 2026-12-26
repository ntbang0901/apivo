//! Data Source thành file CSV đi kèm, để chạy mỗi dòng một vòng.

use crate::{
    Beside,
    legacy::table::{Table, split},
    xml::Element,
};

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
    Table::new(columns, rows)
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
