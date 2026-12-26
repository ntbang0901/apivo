//! Data Source thành file CSV đi kèm, để chạy mỗi dòng một vòng.

mod generator;
mod xlsx;

use crate::{
    Beside,
    legacy::table::{Table, split},
    xml::{self, Element},
};

#[cfg(test)]
mod tests;

/// `config` của một bước `datasource`. `resolve` thay `${…}` trong tên file, trang và ô.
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

/// Giá trị của data source này do app tự sinh.
pub fn is_generated(config: &Element) -> bool {
    let source = config.child("dataSource");
    source.is_some_and(|one| one.value("type").eq_ignore_ascii_case("data generator"))
}

/// Loại dữ liệu chỉ có lúc chạy trong ReadyAPI: nói nó lấy từ đâu để người dùng tự xuất ra.
fn unread(kind: &str, lower: &str, configuration: Option<&Element>) -> String {
    let written = |name: &str| {
        let found = configuration.and_then(|one| one.child(name));
        found.map_or_else(String::new, |one| one.text().trim().to_owned())
    };
    match lower {
        "" => "data source này không ghi loại".to_owned(),
        "jdbc" | "data connection" => {
            "data source này lấy dữ liệu từ cơ sở dữ liệu. Chạy câu truy vấn của nó rồi xuất kết quả"
                .into()
        }
        "xml" | "json" => match written("sourceStep").as_str() {
            "" => format!("data source loại {kind} lấy dữ liệu lúc đang chạy, app chưa làm được"),
            step => format!(
                "data source loại {kind} lấy dữ liệu từ response của bước \"{step}\", app chưa làm được"
            ),
        },
        _ => format!("data source loại {kind} chưa đọc được"),
    }
}

/// Bảng ghi theo dòng (`<row>`) hoặc theo cột (`<property><value>`).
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

/// Một dòng của ReadyAPI là chữ XML: các `con:entry`, mỗi ô một cái.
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

/// Đường dẫn trong project là của máy người tạo, nên chỉ tìm file cùng tên nằm cạnh project.
fn near(written: &str, beside: &dyn Beside) -> Result<(String, Vec<u8>), String> {
    let name = written
        .trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default();
    if name.is_empty() {
        return Err("data source không ghi tên file".into());
    }
    let bytes = beside.read(name).map_err(|_| {
        format!("không thấy file {name} cạnh project. Đổi nó thành CSV có dòng tiêu đề rồi chọn khi chạy")
    })?;
    Ok((name.to_owned(), bytes))
}

/// File chữ ngăn bằng dấu phẩy, không có dòng tiêu đề.
fn file(
    configuration: &Element,
    beside: &dyn Beside,
    resolve: &dyn Fn(&str) -> String,
) -> Result<Vec<Vec<String>>, String> {
    let text = |key: &str| configuration.child_text(key).trim().to_owned();
    // SoapUI bản mở ghi `file`, ReadyAPI ghi `fileName`.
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
        true => Err(format!("file {name} không có dòng dữ liệu nào")),
        false => Ok(rows),
    }
}

/// Bảng tính: đọc từ ô đầu tiên được ghi (`A2`), rộng đúng số property.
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
            "data source này đọc file Excel đời cũ (.xls). Lưu nó thành .xlsx cạnh project rồi nhập \
             lại, hoặc đổi thành CSV"
                .into(),
        );
    }
    let (name, bytes) = near(&written, beside)?;
    let rows = xlsx::read(&bytes, &text("worksheet"), &text("cell"), width)
        .map_err(|why| format!("không đọc được file {name}: {why}"))?;
    match rows.is_empty() {
        true => Err(format!("file {name} không có dòng dữ liệu nào")),
        false => Ok(rows),
    }
}
