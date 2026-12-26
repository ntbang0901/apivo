//! Bảng dữ liệu đi kèm bộ test, ghi thành CSV có dòng tiêu đề như app đọc.

use crate::looks_secret;

pub struct Table {
    pub columns: Vec<String>,
    /// Lý do không lấy được dữ liệu, cho người dùng.
    pub rows: Result<Vec<Vec<String>>, String>,
    /// Cột mật khẩu hay token, để trống vì file này nằm trong workspace.
    pub hidden: Vec<String>,
}

impl Table {
    pub fn new(columns: Vec<String>, rows: Result<Vec<Vec<String>>, String>) -> Self {
        let mut table = Self {
            columns,
            rows,
            hidden: vec![],
        };
        table.hide_secrets();
        table
    }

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

/// Tên file trong thư mục `data/` của workspace, không trùng file đã có.
pub fn data_path(name: &str, taken: &[crate::DataFile]) -> String {
    let stem: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let numbered = (2..).map(|number| format!("data/{stem}-{number}.csv"));
    std::iter::once(format!("data/{stem}.csv"))
        .chain(numbered)
        .find(|path| taken.iter().all(|file| file.path != *path))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_quoted_and_secret_columns_left_empty() {
        let table = Table::new(
            vec!["a".into(), "token".into()],
            Ok(vec![vec!["x,\"y".into(), "kín".into()], vec![]]),
        );
        assert_eq!(table.csv().unwrap(), "a,token\n\"x,\"\"y\",\n,\n");
        assert_eq!(table.hidden, ["token"]);
        assert_eq!(split("1;\"a;\"\"b\";", ';'), ["1", "a;\"b", ""]);
    }
}
