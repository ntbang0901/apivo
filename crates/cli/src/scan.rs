//! `s1post scan`: finds hardcoded keys in a workspace, a Postman collection or any file, to stop them before
//! they get into Git. Only prints masked values.

mod files;

use s1post_core::plural;
use std::{
    collections::HashMap,
    io::{self, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};
use s1post_scan::{
    Confidence, Context, CustomPattern, Finding, IGNORE_FILE, Ignores, PATTERNS_KEY, Scanner,
    comments, walk,
};
use s1post_shared::scan::{MockCode, mock_codes, read_ignores, scanner, spots_in_text};
use s1post_store::{MANIFEST, Parsed, Workspace, kind_of, parse_file};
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
    /// The item's ID when the file is part of a workspace.
    item: Option<String>,
    /// JSON pointer to the field, empty when the file is read as plain text.
    pointer: String,
    /// Name of the field's header, parameter or variable.
    field: String,
    rule: &'static str,
    kind: String,
    confidence: Confidence,
    masked: String,
}

/// A place in a file, keeping the value to compare with the ignore list and to find the line number.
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
        .with_context(|| format!("cannot open {shown}"))?;
    let is_file = !full.is_dir();
    // The printed path, and where to look for `.s1post-scan` for files outside any workspace.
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
    let scanner = scanner(vec![], &own_patterns());
    let mut ignored = HashMap::<PathBuf, Ignores>::new();
    let mut codes = HashMap::<PathBuf, HashMap<String, MockCode>>::new();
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
            // Git still remembers files deleted from the folder.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error).context(format!("cannot read {shown}")),
        };
        report.scanned += 1;
        let space = path
            .ancestors()
            .skip(1)
            .find(|dir| dir.join("s1post.yaml").is_file());
        let home = space.unwrap_or(base);
        if !ignored.contains_key(home) {
            let read = read_ignores(home).with_context(|| home.display().to_string())?;
            ignored.insert(home.to_owned(), read);
        }
        let inside = slashed(&path, home);
        let parsed = space
            .and_then(|_| kind_of(&inside))
            .and_then(|kind| parse_file(kind, &bytes).ok());
        let text = String::from_utf8_lossy(&bytes);
        let mut item = parsed.as_ref().and_then(|parsed| parsed.id.clone());
        let mut spots = spots(&scanner, &inside, &text, parsed)?;
        // The app treats mock code by the field of the mock holding it.
        if !spots.is_empty() && space.is_some() && inside.ends_with(".js") {
            let known = codes.entry(home.to_owned()).or_insert_with(|| {
                let files = Workspace::open(home).ok();
                let found = files.and_then(|files| mock_codes(&files).ok());
                found.unwrap_or_default()
            });
            if let Some(code) = known.get(&inside) {
                item = Some(code.mock.clone());
                for spot in &mut spots {
                    spot.pointer.clone_from(&code.pointer);
                }
            }
        }
        let mut lines = files::Lines::new(&text);
        for spot in spots {
            // Name this place as the app does, so short values ignored there are ignored here too.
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

/// Patterns the user wrote in the app on this machine, so a hook does not pass what the app flags. A CI
/// machine has no app data and uses the built-in patterns only.
fn own_patterns() -> Vec<CustomPattern> {
    let read = || -> Result<_> {
        let Some(db) = vault::open()? else {
            return Ok(vec![]);
        };
        let saved = db.state("", PATTERNS_KEY)?;
        Ok(saved.map_or_else(|| Ok(vec![]), serde_json::from_value)?)
    };
    read().unwrap_or_else(|error| {
        let _ = writeln!(
            io::stderr(),
            "Could not read the app's custom patterns: {error:#}"
        );
        vec![]
    })
}

/// Workspace items and JSON files are read field by field, other files as text.
fn spots(scanner: &Scanner, path: &str, text: &str, parsed: Option<Parsed>) -> Result<Vec<Spot>> {
    if path == MANIFEST {
        let found = spots_in_text(scanner, path, text).into_iter();
        let spots = found.map(|spot| Spot {
            value: spot.value().to_owned(),
            pointer: spot.pointer,
            field: spot.field,
            finding: spot.finding,
        });
        return Ok(spots.collect());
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
    // Handwritten comments are lost when a file is read as an item, but still go into Git.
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
        // A `#` in a description or code does not start a comment, and those fields are checked here.
        aside.retain(|spot| !piece.text.contains(&spot.value));
        found.extend(read(piece.pointer, piece.text, piece.context));
    });
    found.append(&mut aside);
    Ok(found)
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
        0 => format!("No secrets found. Scanned {}.", plural(scanned, "file")),
        count => format!(
            "Found {} in {}.\nMove them into secret variables in the app, or mark them as not secret so the app writes them to {IGNORE_FILE}.",
            plural(count, "possible secret"),
            plural(scanned, "file")
        ),
    });
    if report.skipped > 0 {
        let skipped = report.skipped;
        lines.push(format!(
            "Skipped {}: not text, or larger than 10 MB.",
            plural(skipped, "file")
        ));
    }
    lines.join("\n") + "\n"
}

fn line_of(hit: &Hit) -> String {
    let at = hit.line.map_or_else(String::new, |line| format!(":{line}"));
    let field = match hit.field.as_str() {
        "" => String::new(),
        field => format!(" in field {field}"),
    };
    let sure = match hit.confidence {
        Confidence::Certain => "certain",
        Confidence::High => "high",
        Confidence::Medium => "medium",
        Confidence::Low => "low",
    };
    format!(
        "{}{at}: {}{field}, confidence {sure}: {}",
        hit.file, hit.kind, hit.masked
    )
}
