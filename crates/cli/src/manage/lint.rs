//! `s1post lint`: kiểm tra file của workspace, sửa phần sửa được.

use std::{collections::HashSet, path::Path};

use anyhow::Result;
use s1post_exchange::syntax_error;
use s1post_shared::workspace::real;
use s1post_store::{
    Doc, Finding, FindingCode, Fix, GLOBALS, Kind, MockDoc, Scripts, Workspace, apply_fix, lint,
};
use serde_json::{Value, json};

mod report;

use self::report::report;
use super::{find, out::Out, scripts, search::specs::spec_files, space::Space};
use crate::{
    args::{LintArgs, Severity},
    fail::Fail,
};

/// Sửa một lỗi có thể làm lộ lỗi khác, nhưng không được lặp mãi.
const ROUNDS: usize = 50;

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
            fixed = fix(&root, vault.as_deref(), args.drop_unknown, &inside);
        }
        let findings = lint(&root, vault.as_deref()).into_iter();
        let findings = findings.filter(|one| inside(&one.path));
        let mut all: Vec<_> = findings.map(problem).collect();
        let mut specs = spec_problems(&space.files);
        specs.retain(|one| inside(&one.file));
        all.append(&mut specs);
        all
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
        Kind::Grpc,
        Kind::Mock,
        Kind::Dataset,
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

/// Đặc tả API nằm cạnh collection mà app không đọc nổi.
fn spec_problems(files: &Workspace) -> Vec<Problem> {
    let broken = spec_files(files).into_iter().filter_map(|spec| {
        let problem = spec.problem?;
        let (line, column) = problem.at.unwrap_or((1, 1));
        Some(Problem {
            file: find::relative(files, &spec.path),
            line: line as u64,
            column: column as u64,
            severity: Severity::Error,
            code: "spec".to_owned(),
            message: format!("đặc tả không đọc được: {}", problem.message),
            fixable: false,
        })
    });
    broken.collect()
}

fn fix(
    root: &Path,
    vault: Option<&[String]>,
    drop_unknown: bool,
    inside: &dyn Fn(&str) -> bool,
) -> usize {
    let mut done = 0;
    let mut stuck = HashSet::new();
    for _ in 0..ROUNDS {
        let mut touched = HashSet::new();
        for one in lint(root, vault) {
            let Some(fix) = one.fix.filter(|fix| fixable(fix, drop_unknown)) else {
                continue;
            };
            // Mỗi lượt sửa một chỗ của một file, vì chỗ sau được tìm ra từ nội dung cũ của nó.
            if !inside(&one.path) || stuck.contains(&one.path) || touched.contains(&one.path) {
                continue;
            }
            // Thư mục chứa nó có thể vừa đổi tên.
            if !root.join(&one.path).exists() {
                continue;
            }
            match apply_fix(root, &one.path, &fix) {
                Ok(()) => {
                    done += 1;
                    touched.insert(one.path);
                }
                Err(error) => {
                    crate::note(&format!("Không sửa được {}: {error}", one.path));
                    stuck.insert(one.path);
                }
            }
        }
        if touched.is_empty() {
            break;
        }
    }
    done
}

/// Script của những phần tử này, và của mọi thứ bên trong, sẽ không chạy được.
pub fn broken_scripts(files: &Workspace, ids: &[String]) -> Result<Vec<Value>> {
    let inside: Vec<String> = files
        .entries()
        .filter(|entry| {
            let line = files.lineage(&entry.id);
            line.iter().any(|above| ids.contains(&above.id))
        })
        .map(|entry| find::relative(files, &entry.path))
        .collect();
    let all = script_problems(files, false)?.into_iter();
    Ok(all
        .filter(|one| inside.contains(&one.file))
        .map(|one| json!({"file": one.file, "line": one.line, "message": one.message}))
        .collect())
}

fn script_problems(files: &Workspace, allow_pending: bool) -> Result<Vec<Problem>> {
    let mut all = vec![];
    let mut entries: Vec<_> = files.entries().collect();
    entries.sort_by(|one, two| one.path.cmp(&two.path));
    for entry in entries {
        if let Doc::Mock(doc) = entry.doc.as_ref() {
            all.extend(mock_problems(files, &entry.path, doc));
            continue;
        }
        let scripts: Option<&Scripts> = match entry.doc.as_ref() {
            Doc::Collection(doc) => Some(&doc.scripts),
            Doc::Folder(doc) => Some(&doc.scripts),
            Doc::Request(doc) => Some(&doc.scripts),
            Doc::Environment(_)
            | Doc::Dataset(_)
            | Doc::WebSocket(_)
            | Doc::Grpc(_)
            | Doc::Mock(_) => None,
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

/// Code của mock nằm ở các file `.js` cạnh file mô tả, và có bộ `pm.*` riêng nên chỉ xem cú pháp.
fn mock_problems(files: &Workspace, path: &Path, doc: &MockDoc) -> Vec<Problem> {
    let own = doc.scenarios.iter().filter_map(|scenario| {
        let code = scenario.code.as_deref()?;
        Some((format!("{}.js", scenario.name), code))
    });
    let shared = doc.helpers.iter().flatten();
    let shared = shared.map(|one| (format!("lib/{}.js", one.name), one.code.as_str()));
    let wrong = own.chain(shared).filter_map(|(file, code)| {
        let reason = syntax_error(code)?;
        Some(Problem {
            file: find::relative(files, &path.with_file_name(file)),
            line: 1,
            column: 1,
            severity: Severity::Error,
            code: "script".to_owned(),
            message: format!("lỗi cú pháp: {reason}"),
            fixable: false,
        })
    });
    wrong.collect()
}
