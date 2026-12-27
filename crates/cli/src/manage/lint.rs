//! `s1post lint`: kiểm tra file của workspace, sửa phần sửa được.

use std::{env, path::Path};

use anyhow::{Context, Result};
use s1post_shared::workspace::real;
use s1post_store::{
    Doc, Finding, FindingCode, Fix, GLOBALS, Kind, Scripts, Workspace, apply_fix, id_from, lint,
};
use serde_json::{Value, json};

use super::{find, out::Out, scripts, space::Space};
use crate::{
    args::{LintArgs, LintFormat, Severity},
    fail::Fail,
    text::clean,
};

/// Sửa một lỗi có thể làm lộ lỗi khác, nhưng không được lặp mãi.
const ROUNDS: usize = 5;

struct Problem {
    /// Tính từ thư mục workspace.
    file: String,
    line: u64,
    column: u64,
    severity: Severity,
    code: String,
    message: String,
    fixable: bool,
}

pub fn run(args: &LintArgs, space: &Space, out: &Out) -> Result<u8> {
    let root = space.files.root().to_owned();
    let vault = vault_names(space)?;
    let scope = match &args.place {
        Some(place) => Some(scope(space, place)?),
        None => None,
    };
    let inside = |file: &str| {
        scope.as_deref().is_none_or(|scope| {
            file == scope
                || file
                    .strip_prefix(scope)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    };
    let mut fixed = 0;
    let problems = if args.scripts {
        let files = Workspace::open(&root)?;
        let mut all = script_problems(&files, args.allow_pending)?;
        all.retain(|one| inside(&one.file));
        all
    } else {
        if args.fix {
            fixed = fix(&root, vault.as_deref(), args.drop_unknown, &inside)?;
        }
        let findings = lint(&root, vault.as_deref()).into_iter();
        let findings = findings.filter(|one| inside(&one.path));
        findings.map(problem).collect()
    };
    let errors = count(&problems, Severity::Error);
    let warnings = count(&problems, Severity::Warning);
    report(args, &root, out, &problems, fixed)?;
    if args.format.is_none() && !out.json {
        out.note(&match (errors, warnings, fixed) {
            (0, 0, 0) => "Không có lỗi".to_owned(),
            (errors, warnings, 0) => format!("{errors} lỗi, {warnings} cảnh báo"),
            (errors, warnings, fixed) => {
                format!("Đã sửa {fixed}, còn {errors} lỗi và {warnings} cảnh báo")
            }
        });
    }
    let bad = problems
        .iter()
        .any(|one| one.severity >= args.fail_severity);
    Ok(u8::from(bad))
}

fn count(problems: &[Problem], severity: Severity) -> usize {
    problems
        .iter()
        .filter(|one| one.severity == severity)
        .count()
}

fn vault_names(space: &Space) -> Result<Option<Vec<String>>> {
    Ok(match space.db()? {
        Some(db) => Some(
            db.vault_items()?
                .into_iter()
                .map(|item| item.name)
                .collect(),
        ),
        None => None,
    })
}

/// Đường dẫn trong workspace mà `lint` được gọi cho.
fn scope(space: &Space, place: &str) -> Result<String> {
    let files = &space.files;
    let typed = Path::new(place);
    if place == GLOBALS && !typed.exists() {
        return Ok(format!("{GLOBALS}.yaml"));
    }
    let existing = [typed.to_owned(), files.root().join(typed)]
        .into_iter()
        .find(|path| path.exists());
    if let Some(path) = existing {
        let path = real(&path);
        let inside = path.strip_prefix(real(files.root()));
        let inside = inside.map_err(|_| Fail::usage(format!("{place} nằm ngoài workspace")))?;
        return Ok(find::relative(files, inside));
    }
    let kinds = [
        Kind::Collection,
        Kind::Folder,
        Kind::Request,
        Kind::Environment,
        Kind::WebSocket,
        Kind::Mock,
    ];
    let entry = find::item(files, place, &kinds, "mục")?;
    let path = match entry.kind.has_directory() {
        true => entry.path.parent().unwrap_or(&entry.path),
        false => &entry.path,
    };
    Ok(find::relative(files, path))
}

fn severity(code: FindingCode) -> Severity {
    match code {
        FindingCode::Broken
        | FindingCode::ConflictMarkers
        | FindingCode::DuplicateId
        | FindingCode::MissingReference
        | FindingCode::SecretInFile => Severity::Error,
        FindingCode::UnknownKey
        | FindingCode::BadFileName
        | FindingCode::DuplicateVariable
        | FindingCode::SyncCopy => Severity::Warning,
    }
}

/// Bỏ khóa lạ làm mất thứ người dùng tự ghi, nên phải xin riêng.
fn fixable(fix: &Fix, drop_unknown: bool) -> bool {
    match fix {
        Fix::NewId | Fix::Rename { .. } => true,
        Fix::DropKey { .. } => drop_unknown,
    }
}

fn problem(finding: Finding) -> Problem {
    let code = serde_json::to_value(finding.code).ok();
    let code = code.as_ref().and_then(Value::as_str).unwrap_or_default();
    Problem {
        line: finding.line.unwrap_or(1),
        column: finding.column.unwrap_or(1),
        severity: severity(finding.code),
        code: code.to_owned(),
        fixable: finding.fix.as_ref().is_some_and(|fix| fixable(fix, false)),
        file: finding.path,
        message: finding.message,
    }
}

fn fix(
    root: &Path,
    vault: Option<&[String]>,
    drop_unknown: bool,
    inside: &dyn Fn(&str) -> bool,
) -> Result<usize> {
    let mut done = 0;
    for _ in 0..ROUNDS {
        let findings = lint(root, vault);
        let next = findings.iter().find_map(|one| {
            let fix = one.fix.as_ref().filter(|fix| fixable(fix, drop_unknown))?;
            inside(&one.path).then_some((one.path.clone(), fix.clone()))
        });
        let Some((path, fix)) = next else {
            break;
        };
        apply_fix(root, &path, &fix).with_context(|| format!("không sửa được {path}"))?;
        done += 1;
    }
    Ok(done)
}

fn script_problems(files: &Workspace, allow_pending: bool) -> Result<Vec<Problem>> {
    let mut all = vec![];
    let mut entries: Vec<_> = files.entries().collect();
    entries.sort_by(|one, two| one.path.cmp(&two.path));
    for entry in entries {
        let scripts: Option<&Scripts> = match entry.doc.as_ref() {
            Doc::Collection(doc) => Some(&doc.scripts),
            Doc::Folder(doc) => Some(&doc.scripts),
            Doc::Request(doc) => Some(&doc.scripts),
            Doc::Environment(_) | Doc::Dataset(_) | Doc::WebSocket(_) | Doc::Mock(_) => None,
        };
        let Some(scripts) = scripts else {
            continue;
        };
        let file = find::relative(files, &entry.path);
        let text = std::fs::read_to_string(&entry.path).unwrap_or_default();
        for (key, title, code) in [
            (
                "beforeRequest",
                "script trước khi gửi",
                &scripts.before_request,
            ),
            (
                "afterResponse",
                "script sau response",
                &scripts.after_response,
            ),
        ] {
            if code.is_empty() {
                continue;
            }
            let at = text
                .lines()
                .position(|line| line.trim_start().starts_with(key));
            // Script viết kiểu khối thì nội dung bắt đầu ở dòng ngay dưới tên khóa.
            let start = at.map_or(1, |at| at as u64 + 1);
            let block = at.is_some_and(|at| {
                text.lines()
                    .nth(at)
                    .is_some_and(|line| line.trim_end().ends_with(['|', '-', '+']))
            });
            for wrong in scripts::check(code) {
                all.push(Problem {
                    file: file.clone(),
                    line: start + if block { wrong.line } else { 0 },
                    column: 1,
                    severity: match allow_pending && wrong.pending {
                        true => Severity::Warning,
                        false => Severity::Error,
                    },
                    code: "script".to_owned(),
                    message: format!("{title}: {}", wrong.message),
                    fixable: false,
                });
            }
        }
    }
    Ok(all)
}

/// Đường dẫn gõ lại được từ chỗ đang đứng, để editor và CI mở đúng file.
fn shown(root: &Path, file: &str) -> String {
    let full = root.join(file);
    let here = env::current_dir().map(|here| real(&here));
    match here
        .ok()
        .and_then(|here| full.strip_prefix(here).ok().map(Path::to_owned))
    {
        Some(short) => find::relative_of(&short),
        None => full.display().to_string(),
    }
}

fn report(
    args: &LintArgs,
    root: &Path,
    out: &Out,
    problems: &[Problem],
    fixed: usize,
) -> Result<()> {
    let root = real(root);
    let name = |severity| match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    match args.format {
        Some(LintFormat::Github) => {
            let escape = |text: &str| {
                text.replace('%', "%25")
                    .replace('\r', "%0D")
                    .replace('\n', "%0A")
            };
            let property = |text: &str| escape(text).replace(':', "%3A").replace(',', "%2C");
            let lines: String = problems
                .iter()
                .map(|one| {
                    format!(
                        "::{} file={},line={},col={}::{}\n",
                        name(one.severity),
                        property(&shown(&root, &one.file)),
                        one.line,
                        one.column,
                        escape(&one.message)
                    )
                })
                .collect();
            crate::output::print(lines.as_bytes())
        }
        Some(LintFormat::Gitlab) => {
            let all: Vec<Value> = problems
                .iter()
                .map(|one| {
                    let path = shown(&root, &one.file);
                    let print = id_from(&format!("{path} {} {}", one.line, one.message));
                    json!({
                        "description": one.message,
                        "check_name": one.code,
                        "fingerprint": print,
                        "severity": if one.severity == Severity::Error { "major" } else { "minor" },
                        "location": {"path": path, "lines": {"begin": one.line}},
                    })
                })
                .collect();
            crate::output::print(format!("{:#}\n", Value::from(all)).as_bytes())
        }
        None => {
            let findings: Vec<Value> = problems
                .iter()
                .map(|one| {
                    json!({
                        "file": one.file,
                        "line": one.line,
                        "column": one.column,
                        "severity": name(one.severity),
                        "code": one.code,
                        "message": one.message,
                        "fixable": one.fixable,
                    })
                })
                .collect();
            let all = json!({
                "findings": findings,
                "errors": count(problems, Severity::Error),
                "warnings": count(problems, Severity::Warning),
                "fixed": fixed,
            });
            out.emit(&all, || {
                let lines = problems.iter().map(|one| {
                    let warning = match one.severity {
                        Severity::Warning => "cảnh báo: ",
                        Severity::Error => "",
                    };
                    format!(
                        "{}:{}:{}: {warning}{}\n",
                        clean(&shown(&root, &one.file)),
                        one.line,
                        one.column,
                        clean(&one.message)
                    )
                });
                lines.collect()
            })
        }
    }
}
