use std::io::{self, Cursor, Write};

use zip::write::SimpleFileOptions;

use super::read;
use crate::{Beside, xml};

struct One(&'static str, Vec<u8>);

impl Beside for One {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        match reference == self.0 {
            true => Ok(self.1.clone()),
            false => Err(io::ErrorKind::NotFound.into()),
        }
    }
}

fn csv(kind: &str, configuration: &str, columns: &[&str], beside: &dyn Beside) -> String {
    let columns: String = columns
        .iter()
        .map(|name| format!("<property>{name}</property>"))
        .collect();
    let config = format!(
        "<config><dataSource type=\"{kind}\"><configuration>{configuration}</configuration></dataSource>{columns}</config>"
    );
    let document = xml::parse(config.as_bytes()).unwrap();
    let table = read(&document.root, beside);
    table
        .csv()
        .unwrap_or_else(|| table.rows.err().unwrap_or_default())
}

#[test]
fn a_grid_keeps_its_cells_as_escaped_xml() {
    // ReadyAPI ghi mỗi dòng thành chữ XML: một `con:entry`, hoặc nhiều cái trong `xml-fragment`.
    let one = "<row>&lt;con:entry xmlns:con=\"http://eviware.com/soapui/config\">Hà Nội&lt;/con:entry></row>";
    let many = "<row><![CDATA[<xml-fragment><con:entry xmlns:con=\"u\">a,b</con:entry><con:entry xmlns:con=\"u\"/></xml-fragment>]]></row>";
    let alone = csv("Grid", one, &["city"], &crate::Alone);
    assert_eq!(alone, "city\nHà Nội\n");
    let wrapped = csv("Grid", many, &["x", "y"], &crate::Alone);
    assert_eq!(wrapped, "x,y\n\"a,b\",\n");
}

#[test]
fn a_file_source_is_read_the_way_it_says() {
    let configuration = "<fileName>C:/Users/a/Desktop/ds.txt</fileName><separator>;</separator>\
        <trim>true</trim><charset>Cp1252</charset><quotedValues>false</quotedValues>";
    let text = b" Ren\xe9 ; \"x\"\n\n".to_vec();
    let found = csv(
        "File",
        configuration,
        &["name", "mark"],
        &One("ds.txt", text),
    );
    assert_eq!(found, "name,mark\nRené,\"\"\"x\"\"\"\n");
}

fn workbook(sheets: &[(&str, &str)], shared: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
    let mut add = |path: &str, text: String| {
        zip.start_file(path, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    let names: String = (sheets.iter().enumerate())
        .map(|(at, (name, _))| {
            format!(
                "<sheet name=\"{name}\" sheetId=\"{0}\" r:id=\"r{0}\"/>",
                at + 1
            )
        })
        .collect();
    add(
        "xl/workbook.xml",
        format!("<workbook xmlns:r=\"urn:r\"><sheets>{names}</sheets></workbook>"),
    );
    let links: String = (1..=sheets.len())
        .map(|at| format!("<Relationship Id=\"r{at}\" Target=\"worksheets/sheet{at}.xml\"/>"))
        .collect();
    add(
        "xl/_rels/workbook.xml.rels",
        format!("<Relationships>{links}</Relationships>"),
    );
    add("xl/sharedStrings.xml", format!("<sst>{shared}</sst>"));
    for (at, (_, rows)) in sheets.iter().enumerate() {
        add(
            &format!("xl/worksheets/sheet{}.xml", at + 1),
            format!("<worksheet><sheetData>{rows}</sheetData></worksheet>"),
        );
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn an_excel_sheet_is_read_from_its_first_cell() {
    let rows = "<row r=\"1\"><c r=\"B1\" t=\"str\"><v>tiêu đề</v></c></row>\
        <row r=\"2\"><c r=\"B2\" t=\"s\"><v>0</v></c><c r=\"C2\"><v>12</v></c></row>\
        <row r=\"3\"/>\
        <row r=\"4\"><c r=\"C4\" t=\"inlineStr\"><is><t>chỉ cột hai</t></is></c></row>";
    let shared = "<si><r><t>Hà </t></r><r><t>Nội</t></r></si>";
    let book = workbook(&[("Khác", ""), ("Dữ liệu", rows)], shared);
    let configuration =
        "<file>/Users/a/ds.xlsx</file><worksheet>Dữ liệu</worksheet><cell>B2</cell>";
    let found = csv(
        "Excel",
        configuration,
        &["city", "count"],
        &One("ds.xlsx", book),
    );
    assert_eq!(found, "city,count\nHà Nội,12\n,chỉ cột hai\n");
}

#[test]
fn what_cannot_be_read_says_what_to_do() {
    let reason = |kind: &str, configuration: &str| csv(kind, configuration, &["a"], &crate::Alone);
    let missing = reason("Excel", "<file>x.xlsx</file>");
    assert!(missing.contains("không thấy file x.xlsx"), "{missing}");
    let old = reason("Excel", "<file>x.xls</file>");
    assert!(old.contains(".xlsx"), "{old}");
    let broken = csv(
        "Excel",
        "<file>x.xlsx</file>",
        &["a"],
        &One("x.xlsx", "PK hỏng".into()),
    );
    assert!(broken.contains("x.xlsx"), "{broken}");
    let database = reason("JDBC", "<query>select a from t</query><pass>kín</pass>");
    assert!(
        database.contains("cơ sở dữ liệu") && !database.contains("kín"),
        "{database}"
    );
    let response = reason("XML", "<sourceStep>Tìm đơn</sourceStep>");
    assert!(response.contains("Tìm đơn"), "{response}");
}
