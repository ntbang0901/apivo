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
    let table = read(&document.root, beside, &|text| {
        text.replace("${Ngoài#trang}", "Hai")
    });
    table
        .csv()
        .unwrap_or_else(|| table.rows.err().unwrap_or_default())
}

#[test]
fn a_grid_keeps_its_cells_as_escaped_xml() {
    // ReadyAPI writes each row as XML text: one `con:entry`, or several inside `xml-fragment`.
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

/// Configure a generator as ReadyAPI writes it: type and name by index, params by property name.
fn generators(count: u32, all: &[(&str, &str, &str)]) -> String {
    let parts: String = (all.iter().enumerate())
        .map(|(at, (kind, name, settings))| {
            format!(
                "<GeneratorType{at}>{kind}</GeneratorType{at}><PropertyName{at}>{name}</PropertyName{at}>{settings}"
            )
        })
        .collect();
    format!(
        "<generatedDataCount>{count}</generatedDataCount><generatorsTotalNumber>{}</generatorsTotalNumber>{parts}",
        all.len()
    )
}

#[test]
fn a_data_generator_writes_as_many_rows_as_it_says() {
    let size = "<IntegerDataGeneratorMinValuesize>100</IntegerDataGeneratorMinValuesize>\
        <IntegerDataGeneratorMaxValuesize>300</IntegerDataGeneratorMaxValuesize>\
        <IntegerDataGeneratorStepValuesize>100</IntegerDataGeneratorStepValuesize>\
        <IntegerDataGeneratorConsequentValuessize>true</IntegerDataGeneratorConsequentValuessize>";
    let color = "<ValueFromSetIsSequenceValuecolor>true</ValueFromSetIsSequenceValuecolor>\
        <ValueFromSetStringscolor>Black</ValueFromSetStringscolor>\
        <ValueFromSetStringscolor>Red, dark</ValueFromSetStringscolor>";
    let status =
        "<CustomStringDataGeneratorFormatstatus>placed</CustomStringDataGeneratorFormatstatus>";
    let configuration = generators(
        4,
        &[
            ("INT", "size", size),
            ("SET", "color", color),
            ("CUSTOM", "status", status),
        ],
    );
    let found = csv(
        "Data Generator",
        &configuration,
        &["size", "color", "status"],
        &crate::Alone,
    );
    assert_eq!(
        found,
        "size,color,status\n100,Black,placed\n200,\"Red, dark\",placed\n300,Black,placed\n100,\"Red, dark\",placed\n"
    );
}

#[test]
fn a_data_generator_makes_random_values_of_its_kind() {
    let number = "<IntegerDataGeneratorMinValuenumber>-5</IntegerDataGeneratorMinValuenumber>\
        <IntegerDataGeneratorMaxValuenumber>5</IntegerDataGeneratorMaxValuenumber>\
        <IntegerDataGeneratorConsequentValuesnumber>false</IntegerDataGeneratorConsequentValuesnumber>";
    let pick = "<ValueFromSetStringspick>a</ValueFromSetStringspick><ValueFromSetStringspick>b</ValueFromSetStringspick>";
    let configuration = generators(
        50,
        &[
            ("INT", "number", number),
            ("SET", "pick", pick),
            ("NAME", "who", "<NameTypeName2>FirstName</NameTypeName2>"),
            ("CITY", "town", ""),
            ("BOOL", "flag", ""),
            (
                "COMP",
                "address",
                "<ComputerAddressTypeaddress>IPv4</ComputerAddressTypeaddress>",
            ),
        ],
    );
    let columns = ["number", "pick", "who", "town", "flag", "address"];
    let found = csv("Data Generator", &configuration, &columns, &crate::Alone);
    let rows: Vec<Vec<&str>> = found
        .lines()
        .skip(1)
        .map(|line| line.split(',').collect())
        .collect();
    assert_eq!(rows.len(), 50);
    for row in rows {
        assert!(
            (-5..=5).contains(&row[0].parse::<i64>().unwrap()),
            "{row:?}"
        );
        assert!(["a", "b"].contains(&row[1]), "{row:?}");
        assert!(!row[2].is_empty() && !row[3].is_empty(), "{row:?}");
        assert!(["true", "false"].contains(&row[4]), "{row:?}");
        assert_eq!(
            row[5].parse::<std::net::Ipv4Addr>().map(|_| ()),
            Ok(()),
            "{row:?}"
        );
    }
}

#[test]
fn a_generator_the_app_cannot_copy_is_named() {
    let pattern =
        "<CustomStringDataGeneratorFormatcode>%INT(1,9)-x</CustomStringDataGeneratorFormatcode>";
    for (kind, settings) in [("CUSTOM", pattern), ("SSN", "")] {
        let configuration = generators(3, &[(kind, "code", settings)]);
        let found = csv("Data Generator", &configuration, &["code"], &crate::Alone);
        assert!(
            found.contains("\"code\"") && found.contains(kind),
            "{found}"
        );
    }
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
    assert!(missing.contains("file x.xlsx not found"), "{missing}");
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
        database.contains("database") && !database.contains("kín"),
        "{database}"
    );
    let response = reason("XML", "<sourceStep>Tìm đơn</sourceStep>");
    assert!(response.contains("Tìm đơn"), "{response}");
}

#[test]
fn a_few_kilobytes_cannot_fill_the_memory() {
    // One long text that every cell points at.
    let mut book = zip::ZipWriter::new(Cursor::new(vec![]));
    let mut add = |name: &str, text: &str| {
        book.start_file(name, SimpleFileOptions::default()).unwrap();
        book.write_all(text.as_bytes()).unwrap();
    };
    add(
        "xl/workbook.xml",
        r#"<workbook xmlns:r="r"><sheets><sheet name="A" r:id="1"/></sheets></workbook>"#,
    );
    add(
        "xl/_rels/workbook.xml.rels",
        r#"<Relationships><Relationship Id="1" Target="a.xml"/></Relationships>"#,
    );
    let long = "a".repeat(100_000);
    add(
        "xl/sharedStrings.xml",
        &format!("<sst><si><t>{long}</t></si></sst>"),
    );
    let rows = r#"<row><c t="s"><v>0</v></c></row>"#.repeat(1_000);
    add(
        "xl/a.xml",
        &format!("<worksheet><sheetData>{rows}</sheetData></worksheet>"),
    );
    let book = book.finish().unwrap().into_inner();
    assert!(book.len() < 5_000, "{}", book.len());
    let configuration = "<file>a.xlsx</file><cell>A1</cell>";
    let found = csv("Excel", configuration, &["a"], &One("a.xlsx", book));
    assert!(found.ends_with("too much data"), "{} bytes", found.len());

    let set = format!("<ValueFromSetStringsa>{long}</ValueFromSetStringsa>");
    let generated = generators(1_000, &[("SET", "a", &set)]);
    let found = csv("Data Generator", &generated, &["a"], &crate::Alone);
    assert!(found.ends_with("too much data"), "{} bytes", found.len());
}
