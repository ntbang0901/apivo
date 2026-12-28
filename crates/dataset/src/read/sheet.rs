//! Spreadsheets. xlsx, xlsm and xlsb are read cell by cell; xls and ods have to load the whole file.

use std::{fs::File, io::BufReader, io::Read as _, path::Path};

use calamine::{Data, ExcelDateTime, Reader, Sheets, open_workbook_auto};
use s1post_store::ReadOptions;

use super::{Names, Summary, Watch, extension, failed, open, room};
use crate::{Cell, Column, Sink, Trouble};

const WHOLE_FILE: u64 = 200 * 1024 * 1024;

pub(super) fn read(
    path: &Path,
    options: &ReadOptions,
    sink: &mut dyn Sink,
    watch: &mut Watch<'_>,
) -> Result<Summary, Trouble> {
    let size = std::fs::metadata(path)
        .map_err(|error| failed(path, error))?
        .len();
    if matches!(extension(path).as_str(), "xls" | "ods") && size > WHOLE_FILE {
        return Err(Trouble::file(
            "xls and ods files over 200 MB are not supported; save the file as xlsx",
        ));
    }
    let mut book = open_workbook_auto(path).map_err(|error| unreadable(path, &error))?;
    let sheets = book.sheet_names().to_vec();
    let name = match &options.sheet {
        Some(wanted) => sheets
            .iter()
            .find(|name| *name == wanted)
            .cloned()
            .ok_or_else(|| {
                Trouble::file(format!(
                    "no sheet named {wanted}. Available sheets: {}",
                    sheets.join(", ")
                ))
            })?,
        None => sheets
            .first()
            .cloned()
            .ok_or_else(|| Trouble::file("the file has no sheets"))?,
    };
    let mut rows = Rows {
        sink,
        watch,
        skip: options.skip.unwrap_or_default(),
        names: Names::default(),
        heading: None,
        header: None,
        at: 0,
        current: vec![],
        full: false,
    };
    match &mut book {
        Sheets::Xlsx(book) => {
            let mut cells = book
                .worksheet_cells_reader(&name)
                .map_err(|error| unreadable(path, &error))?;
            while !rows.full
                && let Some(cell) = cells
                    .next_cell()
                    .map_err(|error| unreadable(path, &error))?
            {
                rows.cell(
                    cell.get_position(),
                    convert(cell.get_value().clone().into()),
                )?;
            }
        }
        Sheets::Xlsb(book) => {
            let mut cells = book
                .worksheet_cells_reader(&name)
                .map_err(|error| unreadable(path, &error))?;
            while !rows.full
                && let Some(cell) = cells
                    .next_cell()
                    .map_err(|error| unreadable(path, &error))?
            {
                rows.cell(
                    cell.get_position(),
                    convert(cell.get_value().clone().into()),
                )?;
            }
        }
        book => {
            let range = book
                .worksheet_range(&name)
                .map_err(|error| unreadable(path, &error))?;
            let (top, left) = range.start().unwrap_or_default();
            for (row, column, value) in range.used_cells() {
                if rows.full {
                    break;
                }
                let at = (top + row as u32, left + column as u32);
                rows.cell(at, convert(value.clone()))?;
            }
        }
    }
    rows.end()?;
    rows.title(u32::MAX)?;
    Ok(Summary {
        used: ReadOptions {
            sheet: Some(name),
            skip: options.skip,
            ..ReadOptions::default()
        },
        sheets,
        ..Summary::default()
    })
}

struct Rows<'a, 'w> {
    sink: &'a mut dyn Sink,
    watch: &'a mut Watch<'w>,
    skip: u32,
    names: Names,
    /// The header row, waiting for the first data row to know which column the table starts at.
    heading: Option<Vec<(u32, Cell)>>,
    /// First column and column count of the table.
    header: Option<(u32, usize)>,
    at: u32,
    current: Vec<(u32, Cell)>,
    full: bool,
}

impl Rows<'_, '_> {
    /// Cells arrive by row, then by column.
    fn cell(&mut self, (row, column): (u32, u32), value: Cell) -> Result<(), Trouble> {
        if row != self.at {
            self.end()?;
            self.at = row;
            if row % 1000 == 0 {
                self.watch.check()?;
            }
        }
        if value != Cell::Null && row >= self.skip {
            self.current.push((column, value));
        }
        Ok(())
    }

    fn end(&mut self) -> Result<(), Trouble> {
        let cells = std::mem::take(&mut self.current);
        if cells.is_empty() || self.full {
            return Ok(());
        }
        if self.header.is_none() && self.heading.is_none() {
            self.heading = Some(cells);
            return Ok(());
        }
        self.title(cells.first().map_or(u32::MAX, |(column, _)| *column))?;
        let (left, width) = self.header.unwrap_or_default();
        let mut row = vec![Cell::Null; width];
        for (column, value) in cells {
            let Some(at) = column.checked_sub(left).map(|at| at as usize) else {
                continue;
            };
            if at >= row.len() {
                self.widen(at + 1, &[])?;
                row.resize(at + 1, Cell::Null);
            }
            row[at] = value;
        }
        self.full = !self.sink.row(row)?;
        Ok(())
    }

    /// Name the columns. A column with data before the first name, such as the unnamed index column of
    /// pandas, is still a column.
    fn title(&mut self, first: u32) -> Result<(), Trouble> {
        let Some(cells) = self.heading.take() else {
            return Ok(());
        };
        let left = cells.first().map_or(0, |(column, _)| first.min(*column));
        let right = cells.last().map_or(left, |(column, _)| *column);
        let mut texts = vec![String::new(); (right - left) as usize + 1];
        for (column, value) in cells {
            texts[(column - left) as usize] = value.to_text();
        }
        self.header = Some((left, 0));
        self.widen(texts.len(), &texts)
    }

    fn widen(&mut self, width: usize, texts: &[String]) -> Result<(), Trouble> {
        let Some((left, known)) = self.header else {
            return Ok(());
        };
        for at in known..width {
            room(at)?;
            let name = self
                .names
                .take(texts.get(at).map_or("", String::as_str), at);
            self.sink.column(Column {
                name,
                kind: String::new(),
            })?;
        }
        self.header = Some((left, width.max(known)));
        Ok(())
    }
}

fn convert(value: Data) -> Cell {
    match value {
        Data::Empty => Cell::Null,
        Data::Int(value) => Cell::Int(value),
        // Excel stores every number as a float; a whole one is shown to the user as an integer.
        Data::Float(value) if value.fract() == 0.0 && value.abs() < 9e15 => Cell::Int(value as i64),
        Data::Float(value) => Cell::Real(value),
        Data::Bool(value) => Cell::Bool(value),
        Data::String(text) => Cell::Text(text),
        Data::DateTime(when) => date(when),
        Data::DateTimeIso(text) | Data::DurationIso(text) => Cell::Text(text),
        Data::Error(error) => Cell::Text(error.to_string()),
    }
}

fn date(when: ExcelDateTime) -> Cell {
    if when.is_duration() {
        return Cell::Real(when.as_f64());
    }
    let (year, month, day, hour, minute, second, _) = when.to_ymd_hms_milli();
    let mut text = format!("{year:04}-{month:02}-{day:02}");
    if (hour, minute, second) != (0, 0, 0) {
        text = format!("{text} {hour:02}:{minute:02}:{second:02}");
    }
    Cell::Text(text)
}

fn unreadable(path: &Path, error: &dyn std::fmt::Display) -> Trouble {
    // A password-protected Office file is no longer a zip but a "compound file" wrapped around it.
    let mut head = [0; 4];
    let wrapped = open(path)
        .map(|mut file: File| BufReader::new(&mut file).read_exact(&mut head).is_ok())
        .is_ok_and(|read| read && head == [0xd0, 0xcf, 0x11, 0xe0]);
    let text = error.to_string();
    if (wrapped && extension(path) != "xls") || text.to_lowercase().contains("password") {
        return Trouble::file(
            "the file is password protected; remove the password, then try again",
        );
    }
    if !path.exists() {
        return failed(path, std::io::ErrorKind::NotFound.into());
    }
    Trouble::file(format!(
        "could not read the spreadsheet; the file may be corrupted ({text})"
    ))
}
