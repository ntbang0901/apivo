//! Read one sheet of an `.xlsx` file: a ZIP of XML files.

use std::io::{Cursor, Read};

use zip::ZipArchive;

use super::Room;
use crate::xml::{self, Document, Element};

/// Each part is at most this large once unpacked, so a malicious archive cannot exhaust memory.
const MOST: u64 = 16 * 1024 * 1024;

type Book<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// Rows from cell `first` down, `width` cells each. Fully empty rows are dropped. An empty `sheet` means the
/// first sheet.
pub fn read(
    bytes: &[u8],
    sheet: &str,
    first: &str,
    width: usize,
) -> Result<Vec<Vec<String>>, String> {
    let mut book =
        ZipArchive::new(Cursor::new(bytes)).map_err(|_| "the file is corrupted".to_owned())?;
    let shared = shared_strings(&mut book);
    let path = sheet_path(&mut book, sheet)?;
    let page = part(&mut book, &path)?;
    let (column, row) = position(first).unwrap_or((0, 1));
    let mut found = vec![];
    let mut room = Room::new();
    for line in page.root.descendants() {
        if line.name != "row" {
            continue;
        }
        let number: usize = line.value("r").parse().unwrap_or(row);
        if number < row {
            continue;
        }
        let mut cells = vec![String::new(); width];
        for (at, cell) in line.children_named("c").enumerate() {
            let index = position(cell.value("r")).map_or(at, |(index, _)| index);
            if let Some(slot) = index.checked_sub(column).and_then(|at| cells.get_mut(at)) {
                let text = value(cell, &shared);
                room.spend(text.len())?;
                *slot = text;
            }
        }
        if cells.iter().any(|one| !one.is_empty()) {
            room.spend(width * size_of::<String>())?;
            found.push(cells);
        }
    }
    Ok(found)
}

fn part(book: &mut Book, path: &str) -> Result<Document, String> {
    let entry = book
        .by_name(path)
        .map_err(|_| format!("the file is missing part {path}"))?;
    let mut bytes = vec![];
    entry
        .take(MOST + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "the file is corrupted".to_owned())?;
    if bytes.len() as u64 > MOST {
        return Err("the spreadsheet is too large".into());
    }
    xml::parse(&bytes).map_err(|_| "the file is corrupted".to_owned())
}

/// A text cell only stores an index into the shared list. A file without text cells has no list.
fn shared_strings(book: &mut Book) -> Vec<String> {
    let Ok(document) = part(book, "xl/sharedStrings.xml") else {
        return vec![];
    };
    document.root.children_named("si").map(written).collect()
}

/// The text of a cell, joining formatted runs and leaving out phonetic guides.
fn written(node: &Element) -> String {
    node.elements()
        .map(|one| match one.name.as_str() {
            "t" => one.text(),
            "r" => one.child_text("t"),
            _ => String::new(),
        })
        .collect()
}

fn sheet_path(book: &mut Book, wanted: &str) -> Result<String, String> {
    let workbook = part(book, "xl/workbook.xml")?;
    let sheets: Vec<&Element> = workbook
        .root
        .descendants()
        .into_iter()
        .filter(|one| one.name == "sheet")
        .collect();
    let sheet = match wanted {
        "" => sheets.first(),
        wanted => sheets.iter().find(|one| one.value("name") == wanted),
    };
    let sheet = sheet.ok_or_else(|| format!("there is no sheet \"{wanted}\""))?;
    let id = sheet
        .attributes()
        .find(|(name, _)| name.ends_with(":id"))
        .map_or("", |(_, value)| value);
    let links = part(book, "xl/_rels/workbook.xml.rels")?;
    let target = links
        .root
        .elements()
        .find(|one| one.value("Id") == id)
        .map(|one| one.value("Target").to_owned())
        .ok_or("the file is corrupted")?;
    Ok(match target.strip_prefix('/') {
        Some(full) => full.to_owned(),
        None => format!("xl/{target}"),
    })
}

fn value(cell: &Element, shared: &[String]) -> String {
    let stored = cell.child_text("v");
    match cell.value("t") {
        "s" => {
            let index: Option<usize> = stored.trim().parse().ok();
            index
                .and_then(|at| shared.get(at))
                .cloned()
                .unwrap_or_default()
        }
        "inlineStr" => cell.child("is").map(written).unwrap_or_default(),
        "b" => (stored.trim() == "1").to_string(),
        _ => stored,
    }
}

/// `B3` into column 1 (counted from 0), row 3.
fn position(cell: &str) -> Option<(usize, usize)> {
    let digits = cell.find(|c: char| c.is_ascii_digit())?;
    let (letters, row) = cell.split_at(digits);
    let column = letters.chars().try_fold(0_usize, |sum, letter| {
        let digit = letter.to_ascii_uppercase() as usize;
        let digit = digit.checked_sub('A' as usize).filter(|one| *one < 26)?;
        sum.checked_mul(26)?.checked_add(digit + 1)
    })?;
    Some((column.checked_sub(1)?, row.parse().ok()?))
}
