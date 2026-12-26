//! Các bước data source của một test case thành một file dữ liệu và "Cách chạy đã lưu".

use std::{cell::Cell, collections::BTreeSet};

use s1post_store::RunConfig;

use super::Converter;
use crate::{
    DataFile,
    legacy::table::{Table, data_path},
    soapui::{
        datasource,
        expand::{Expanded, Scope, expand},
    },
    xml::Element,
};

/// Đủ cho một đợt chạy, và chặn các data source lồng nhau nhân thành file khổng lồ.
const MOST_ROWS: usize = 10_000;

/// Một data source đã đọc được của test case.
pub(super) struct Source<'a> {
    step: String,
    config: &'a Element,
    table: Table,
    /// Tên file, trang hay ô của nó lấy giá trị từ một data source đứng trước.
    depends: bool,
}

/// Bảng gộp: mỗi cột nhớ nó của data source nào.
#[derive(Default)]
struct Merged {
    columns: Vec<(String, String)>,
    rows: Vec<Vec<String>>,
}

impl Merged {
    /// Ghép ngang: bên ít dòng hơn giữ dòng đầu, như data source không nằm trong vòng lặp.
    fn beside(&mut self, step: &str, table: &Table) {
        let new = table.rows.as_deref().unwrap_or_default();
        let count = match self.columns.is_empty() {
            true => new.len(),
            false => self.rows.len().max(new.len()),
        };
        let pick = |rows: &[Vec<String>], at: usize, width: usize| {
            let mut row = rows.get(at).or(rows.first()).cloned().unwrap_or_default();
            row.resize(width, String::new());
            row
        };
        self.rows = (0..count)
            .map(|at| {
                let mut row = pick(&self.rows, at, self.columns.len());
                row.extend(pick(new, at, table.columns.len()));
                row
            })
            .collect();
        self.add_columns(step, &table.columns);
    }

    fn add_columns(&mut self, step: &str, columns: &[String]) {
        let columns = columns.iter().map(|name| (step.to_owned(), name.clone()));
        self.columns.extend(columns);
    }

    /// Tên biến trùng giữa các data source thì giữ cột đứng trước.
    fn into_table(self) -> Table {
        let mut seen = BTreeSet::new();
        let kept: Vec<bool> = self
            .columns
            .iter()
            .map(|(_, name)| seen.insert(name.clone()))
            .collect();
        let keep = |row: Vec<String>| {
            let cells = row.into_iter().zip(&kept);
            cells
                .filter(|(_, kept)| **kept)
                .map(|(cell, _)| cell)
                .collect()
        };
        let columns = self.columns.into_iter().map(|(_, name)| name).collect();
        Table {
            columns: keep(columns),
            rows: Ok(self.rows.into_iter().take(MOST_ROWS).map(keep).collect()),
            hidden: vec![],
        }
    }
}

impl<'a> Converter<'a> {
    pub(super) fn data_source(
        &mut self,
        step: &Element,
        config: &'a Element,
        scope: &Scope,
        sources: &mut Vec<Source<'a>>,
    ) {
        let depends = Cell::new(false);
        let resolve = |text: &str| {
            self.known(text, scope, |source, column| {
                let source = sources.iter().find(|one| one.step == source)?;
                let at = source.table.columns.iter().position(|one| one == column)?;
                depends.set(true);
                source.table.rows.as_ref().ok()?.first()?.get(at).cloned()
            })
        };
        let table = datasource::read(config, self.beside, &resolve);
        if let Err(reason) = &table.rows {
            let columns = table.columns.join(", ");
            self.note_here(format!(
                "{reason}. Tạo file CSV có các cột {columns} rồi chọn khi chạy"
            ));
            return;
        }
        sources.push(Source {
            step: step.value("name").to_owned(),
            config,
            table,
            depends: depends.get(),
        });
    }

    /// App chạy mỗi đợt một file, nên mọi data source của test case nằm chung một file.
    pub(super) fn data_file(
        &mut self,
        sources: Vec<Source<'a>>,
        scope: &Scope,
        case_id: &str,
        case_name: &str,
    ) {
        if sources.is_empty() {
            return;
        }
        let mut merged = Merged::default();
        let mut hidden = BTreeSet::new();
        let mut generated = false;
        for source in &sources {
            hidden.extend(source.table.hidden.iter().cloned());
            generated |= datasource::is_generated(source.config);
            match source.depends {
                true => self.nested(source, scope, &mut merged),
                false => merged.beside(&source.step, &source.table),
            }
        }
        let mut table = merged.into_table();
        table.hidden = hidden.into_iter().collect();
        let Some(text) = table.csv() else {
            return;
        };
        let project = self.project.root.value("name");
        let path = data_path(&format!("{project}-{case_name}"), &self.files);
        self.note_here(format!(
            "dữ liệu của data source nằm trong file {path}. Để chạy test case với dữ liệu đó, chọn \"{case_name} với dữ liệu\" trong \"Cách chạy đã lưu\""
        ));
        if generated {
            self.note_here(format!(
                "giá trị tự sinh trong file {path} được sinh sẵn một lần lúc nhập, không đổi giữa các lần chạy"
            ));
        }
        if !table.hidden.is_empty() {
            table.declare_hidden(&mut self.variables);
            self.note_here(table.hidden_note());
        }
        self.runs.push(RunConfig {
            name: format!("{case_name} với dữ liệu"),
            items: vec![case_id.to_owned()],
            data: path.clone(),
            ..RunConfig::default()
        });
        self.files.push(DataFile { path, text });
    }

    /// Đọc lại data source cho từng dòng đã gộp, như hai vòng lặp lồng nhau.
    fn nested(&mut self, source: &Source, scope: &Scope, merged: &mut Merged) {
        let mut rows = vec![];
        let mut failed = (0, String::new());
        for outer in &merged.rows {
            if rows.len() >= MOST_ROWS {
                break;
            }
            let resolve = |text: &str| {
                self.known(text, scope, |step, column| {
                    let found = (merged.columns.iter())
                        .position(|(from, name)| from == step && name == column)?;
                    outer.get(found).cloned()
                })
            };
            match datasource::read(source.config, self.beside, &resolve).rows {
                Ok(inner) => rows.extend(inner.into_iter().map(|cells| {
                    let mut row = outer.clone();
                    row.extend(cells);
                    row
                })),
                Err(reason) => failed = (failed.0 + 1, reason),
            }
        }
        if failed.0 > 0 {
            self.note_here(format!(
                "file dữ liệu bỏ {} dòng không đọc được data source \"{}\": {}",
                failed.0, source.step, failed.1
            ));
        }
        merged.rows = rows;
        merged.add_columns(&source.step, &source.table.columns);
    }

    /// Thay những `${…}` đã biết giá trị ngay lúc nhập. `cell` cho giá trị của `${data source#cột}`.
    fn known(
        &self,
        text: &str,
        scope: &Scope,
        cell: impl Fn(&str, &str) -> Option<String>,
    ) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once("${")
            && let Some((inside, after)) = after.split_once('}')
        {
            out.push_str(before);
            let from_source = inside
                .split_once('#')
                .and_then(|(source, column)| cell(source, column));
            let value = from_source.or_else(|| self.property(&format!("${{{inside}}}"), scope));
            out += &value.unwrap_or_else(|| format!("${{{inside}}}"));
            rest = after;
        }
        out + rest
    }

    /// Giá trị của một property không bí mật.
    fn property(&self, reference: &str, scope: &Scope) -> Option<String> {
        let variable = expand(reference, scope, &self.names, &mut Expanded::default());
        let name = variable.strip_prefix("{{")?.strip_suffix("}}")?;
        let found = self.variables.list.iter().find(|one| one.name == name)?;
        let value = found.value.as_ref()?.as_str()?;
        (!found.secret && !value.is_empty()).then(|| value.to_owned())
    }
}
