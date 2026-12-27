//! `s1post scan`: tìm khóa viết thẳng trong workspace, collection của Postman hay một file bất kỳ, để
//! chặn trước khi vào Git. Chỉ in bản đã che.

mod files;

use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};
use s1post_runner::Redactor;
use s1post_scan::{
    Confidence, Context, CustomPattern, Finding, IGNORE_FILE, Ignores, NamedField, PATTERNS_KEY,
    Scanner, comments, walk,
};
use s1post_store::{MANIFEST, Manifest, Parsed, kind_of, parse_file};
use serde::Serialize;

use crate::{args::ScanArgs, output, text::clean, vault};

#[derive(Serialize)]
struct Report {
    scanned: usize,
    skipped: usize,
    findings: Vec<Hit>,
}

#[derive(Serialize)]
struct Hit {
    file: String,
    line: Option<usize>,
    /// ID của phần tử khi file là một phần của workspace.
    item: Option<String>,
    /// JSON pointer tới ô, trống khi file được đọc như chữ thường.
    pointer: String,
    /// Tên header, tham số hay biến của ô.
    field: String,
    rule: &'static str,
    kind: String,
    confidence: Confidence,
    masked: String,
}

/// Một chỗ trong file, còn giữ giá trị để đối chiếu với danh sách bỏ qua và tìm ra số dòng.
struct Spot {
    pointer: String,
    field: String,
    value: String,
    finding: Finding,
}

pub fn scan(args: &ScanArgs) -> Result<u8> {
    let report = look(&args.target)?;
    if args.json {
        let mut text = serde_json::to_vec_pretty(&report)?;
        text.push(b'\n');
        output::print(&text)?;
    } else {
        output::print(clean(&describe(&report)).as_bytes())?;
    }
    Ok(u8::from(!report.findings.is_empty()))
}

fn look(target: &Path) -> Result<Report> {
    let shown = target.display();
    let full = target
        .canonicalize()
        .with_context(|| format!("không mở được {shown}"))?;
    let is_file = !full.is_dir();
    // Đường dẫn in ra và chỗ để tìm `.s1post-scan` của file không thuộc workspace nào.
    let base = if is_file {
        full.parent().unwrap_or(&full)
    } else {
        &full
    };
    let listed = if is_file {
        vec![full.clone()]
    } else {
        files::under(&full)?
    };
    // Cùng danh sách tên nhạy cảm với bộ che và với app.
    let names = Redactor::new();
    let scanner = Scanner::new(move |name| names.field(name, "?") != "?").custom(&own_patterns());
    let mut ignored = HashMap::<PathBuf, Ignores>::new();
    let mut report = Report {
        scanned: 0,
        skipped: 0,
        findings: vec![],
    };
    for path in listed {
        let shown = if is_file {
            target.display().to_string()
        } else {
            slashed(&path, base)
        };
        let bytes = match files::read(&path) {
            Ok(files::Read::Text(bytes)) => bytes,
            Ok(files::Read::Skipped) => {
                report.skipped += 1;
                continue;
            }
            // Git còn nhớ file đã xóa khỏi thư mục.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error).context(format!("không đọc được {shown}")),
        };
        report.scanned += 1;
        let space = path
            .ancestors()
            .skip(1)
            .find(|dir| dir.join("s1post.yaml").is_file());
        let home = space.unwrap_or(base);
        if !ignored.contains_key(home) {
            ignored.insert(home.to_owned(), read_ignores(home)?);
        }
        let inside = slashed(&path, home);
        let parsed = space
            .and_then(|_| kind_of(&inside))
            .and_then(|kind| parse_file(kind, &bytes).ok());
        let text = String::from_utf8_lossy(&bytes);
        let item = parsed.as_ref().and_then(|parsed| parsed.id.clone());
        let spots = spots(&scanner, &inside, &text, parsed)?;
        let mut lines = files::Lines::new(&text);
        for spot in spots {
            // Cách gọi chỗ này trùng với app, để giá trị ngắn đã bỏ qua ở đó cũng được bỏ qua ở đây.
            let line = lines.of(&spot.value);
            let owner = item.as_deref().filter(|_| !spot.pointer.is_empty());
            let place = format!("{}{}", owner.unwrap_or(&inside), spot.pointer);
            if ignored[home].covers(&spot.value, &place) {
                continue;
            }
            report.findings.push(Hit {
                file: shown.clone(),
                line,
                item: item.clone(),
                pointer: spot.pointer,
                field: spot.field,
                rule: spot.finding.rule,
                kind: spot.finding.kind_name(),
                confidence: spot.finding.confidence,
                masked: spot.finding.masked,
            });
        }
    }
    Ok(report)
}

/// Mẫu người dùng viết trong app trên máy này, để hook không bỏ qua thứ app vẫn nhắc. Máy CI không
/// có dữ liệu của app thì chỉ dùng mẫu có sẵn.
fn own_patterns() -> Vec<CustomPattern> {
    let read = || -> Result<_> {
        let Some(db) = vault::open()? else {
            return Ok(vec![]);
        };
        let saved = db.state("", PATTERNS_KEY)?;
        Ok(saved.map_or_else(|| Ok(vec![]), serde_json::from_value)?)
    };
    read().unwrap_or_else(|error| {
        let _ = writeln!(io::stderr(), "Chưa đọc được mẫu riêng của app: {error:#}");
        vec![]
    })
}

/// Phần tử của workspace và file JSON được đọc theo từng ô, file khác đọc như chữ.
fn spots(scanner: &Scanner, path: &str, text: &str, parsed: Option<Parsed>) -> Result<Vec<Spot>> {
    let manifest = (path == MANIFEST).then(|| Manifest::parse(text)).flatten();
    if let Some(manifest) = manifest {
        return Ok(in_presets(scanner, text, &manifest));
    }
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str());
    let read = |pointer: &str, text: &str, context: Context<'_>| {
        let found = scanner.scan(text, context).into_iter();
        let spots = found.map(|finding| Spot {
            pointer: pointer.to_owned(),
            field: context.name().to_owned(),
            value: text[finding.range.clone()].to_owned(),
            finding,
        });
        spots.collect::<Vec<_>>()
    };
    // Chú thích viết tay mất đi khi đọc file thành phần tử, nhưng vẫn vào Git.
    let mut aside = vec![];
    if parsed.is_some() {
        aside.extend(comments(text).flat_map(|(_, said)| read("", said, Context::Text)));
    }
    let value = match parsed {
        Some(parsed) => serde_json::to_value(parsed.doc)?,
        None => {
            let json = (extension == Some("json"))
                .then(|| serde_json::from_str(text).ok())
                .flatten();
            match json {
                Some(value) => value,
                None => return Ok(read("", text, files::context_of(extension))),
            }
        }
    };
    let mut found = vec![];
    walk(&value, &mut |piece| {
        // Dấu `#` trong mô tả hay trong mã không mở chú thích, và những ô đó được xét ở đây.
        aside.retain(|spot| !piece.text.contains(&spot.value));
        found.extend(read(piece.pointer, piece.text, piece.context));
    });
    found.append(&mut aside);
    Ok(found)
}

/// `s1post.yaml` được xét nguyên văn, trừ các mẫu header: ở đó tên header cho biết ô nào giữ bí mật.
fn in_presets(scanner: &Scanner, text: &str, manifest: &Manifest) -> Vec<Spot> {
    let presets = manifest.header_presets.iter();
    let fields = presets.flat_map(|preset| {
        preset.headers.iter().map(|header| NamedField {
            owner: &preset.name,
            name: &header.name,
            value: header.value.as_deref().unwrap_or_default(),
        })
    });
    let found = scanner.scan_with_fields(text, fields).into_iter();
    found
        .map(|one| Spot {
            pointer: String::new(),
            field: one.field.map_or("", |field| field.name).to_owned(),
            value: one.value,
            finding: one.finding,
        })
        .collect()
}

fn read_ignores(dir: &Path) -> Result<Ignores> {
    let path = dir.join(IGNORE_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => Ignores::parse(&text)
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("không dùng được {}", path.display())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Ignores::new()),
        Err(error) => Err(error).context(format!("không đọc được {}", path.display())),
    }
}

fn slashed(path: &Path, base: &Path) -> String {
    let inside = path.strip_prefix(base).unwrap_or(path);
    let parts: Vec<_> = inside.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

fn describe(report: &Report) -> String {
    let mut lines: Vec<String> = report.findings.iter().map(line_of).collect();
    let scanned = report.scanned;
    lines.push(match report.findings.len() {
        0 => format!("Không thấy bí mật nào. Đã xét {scanned} file."),
        count => format!(
            "Thấy {count} chỗ nghi là bí mật. Đã xét {scanned} file.\nCất chúng vào biến bí mật trong app, hoặc đánh dấu không phải bí mật để app ghi vào {IGNORE_FILE}."
        ),
    });
    if report.skipped > 0 {
        let skipped = report.skipped;
        lines.push(format!(
            "Chưa xét {skipped} file không phải chữ hoặc lớn hơn 10 MB."
        ));
    }
    lines.join("\n") + "\n"
}

fn line_of(hit: &Hit) -> String {
    let at = hit.line.map_or_else(String::new, |line| format!(":{line}"));
    let field = match hit.field.as_str() {
        "" => String::new(),
        field => format!(" ở ô {field}"),
    };
    let sure = match hit.confidence {
        Confidence::Certain => "chắc chắn",
        Confidence::High => "cao",
        Confidence::Medium => "vừa",
        Confidence::Low => "thấp",
    };
    format!(
        "{}{at}: {}{field}, độ chắc {sure}: {}",
        hit.file, hit.kind, hit.masked
    )
}
