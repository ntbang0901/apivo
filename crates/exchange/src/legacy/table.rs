//! Bảng dữ liệu đi kèm bộ test, ghi thành CSV có dòng tiêu đề như app đọc.

use super::variables::{Variables, clean};
use crate::{DataFile, looks_secret};

pub struct Table {
    pub columns: Vec<String>,
    /// Lý do không lấy được dữ liệu, cho người dùng.
    pub rows: Result<Vec<Vec<String>>, String>,
    /// Cột mật khẩu hay token, không chép vào file vì file này nằm trong workspace. Bỏ hẳn cột chứ
    /// không để trống, vì ô trống sẽ đè lên biến cùng tên khi chạy.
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
        let kept: Vec<bool> = self
            .columns
            .iter()
            .map(|name| !looks_secret(name, ""))
            .collect();
        if !kept.contains(&false) {
            return;
        }
        if !kept.contains(&true) {
            self.rows = Err("dữ liệu chỉ có cột mật khẩu hay token nên không ghi ra file".into());
            return;
        }
        for row in rows {
            let mut index = 0;
            row.retain(|_| {
                index += 1;
                kept.get(index - 1).copied().unwrap_or(false)
            });
        }
        let (columns, hidden) = std::mem::take(&mut self.columns)
            .into_iter()
            .zip(kept)
            .partition::<Vec<_>, _>(|(_, kept)| *kept);
        self.columns = columns.into_iter().map(|(name, _)| name).collect();
        self.hidden = hidden.into_iter().map(|(name, _)| name).collect();
    }

    /// Cột bị bỏ vẫn cần giá trị, nên thành biến bí mật trống để người dùng thấy chỗ điền.
    pub fn declare_hidden(&self, variables: &mut Variables) {
        for name in &self.hidden {
            if !variables.has(&clean(name)) {
                variables.secret(name, "");
            }
        }
    }

    pub fn hidden_note(&self) -> String {
        format!(
            "cột {} có vẻ là mật khẩu hay token nên không chép vào file dữ liệu; hãy điền biến bí \
             mật cùng tên của collection trước khi chạy",
            self.hidden.join(", ")
        )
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
pub fn data_path(name: &str, taken: &[DataFile]) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .map(|word| word.trim_matches('-'))
        .filter(|word| !word.is_empty())
        .collect();
    let stem: String = words.join("_").chars().take(80).collect();
    let stem = if stem.is_empty() {
        "du_lieu".into()
    } else {
        stem
    };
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
    fn cells_are_quoted_and_secret_columns_left_out() {
        let table = Table::new(
            vec!["a".into(), "token".into(), "b".into()],
            Ok(vec![vec!["x,\"y".into(), "kín".into(), "1".into()], vec![]]),
        );
        assert_eq!(table.csv().unwrap(), "a,b\n\"x,\"\"y\",1\n,\n");
        assert_eq!(table.hidden, ["token"]);
        let only = Table::new(vec!["token".into()], Ok(vec![vec!["kín".into()]]));
        assert!(only.csv().is_none() && only.rows.is_err());
        assert_eq!(
            data_path("Cửa hàng 🛒-Đặt a-b", &[]),
            "data/Cửa_hàng_Đặt_a-b.csv"
        );
        assert_eq!(split("1;\"a;\"\"b\";", ';'), ["1", "a;\"b", ""]);
    }
}
