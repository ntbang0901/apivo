//! `s1post init` và `s1post status`: dựng workspace trong một repo có sẵn, và xem repo đã sẵn sàng
//! tới đâu.

mod note;

use std::{
    env, fs,
    io::{self, IsTerminal, Read},
    path::{self, Path, PathBuf},
};

use anyhow::{Context, Result};
use s1post_git::Git;
use s1post_shared::workspace::real;
use s1post_store::Workspace;
use serde_json::{Value, json};

use super::{
    find, import,
    out::Out,
    space::{self, HOME_IN_REPO, Space},
    workspace,
};
use crate::{
    args::{InitArgs, StatusArgs},
    ask::{Answer, line},
    fail::{Code, Fail},
    vault,
};

/// Thư mục không chứa đặc tả của chính dự án.
const SKIPPED: [&str; 7] = [
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    "out",
    HOME_IN_REPO,
];
const DEPTH: usize = 3;
/// Đọc chừng này đầu file là đủ biết nó có phải đặc tả không.
const HEAD: u64 = 4096;

pub async fn init(args: &InitArgs, out: &Out) -> Result<u8> {
    let here = env::current_dir().context("không biết đang đứng ở thư mục nào")?;
    let project = match &args.dir {
        Some(dir) => path::absolute(dir).with_context(|| dir.display().to_string())?,
        None => real(&here),
    };
    if project.is_file() {
        return Err(Fail::usage(format!("{} là file, cần một thư mục", project.display())).into());
    }
    let existing = existing(&project);
    let target = match &existing {
        Some(root) => root.clone(),
        // Người dùng đã chỉ đúng chỗ, hoặc ở đó chưa có gì để lẫn vào.
        None if args.dir.is_some() || is_bare(&project) => project.clone(),
        None => project.join(HOME_IN_REPO),
    };
    let mut unread = vec![];
    let spec = match (&existing, args.no_spec, &args.spec) {
        (_, true, _) => None,
        (_, _, Some(file)) => Some(path::absolute(file)?),
        // Workspace đã có thì không tự nhập thêm, kẻo chạy lại là thêm một bản.
        (Some(_), ..) => None,
        (None, ..) => only_spec(&project, &mut unread)?,
    };
    if let Some(spec) = &spec
        && !spec.is_file()
    {
        return Err(Fail::not_found(format!("không có file {}", spec.display())).into());
    }
    if let Some(spec) = &spec
        && existing.is_none()
    {
        import::check(&spec.display().to_string())
            .await
            .context("không đọc được đặc tả nên chưa tạo gì")?;
    }
    if !unread.is_empty() {
        let names: Vec<_> = unread
            .iter()
            .map(|path| {
                let path = path.strip_prefix(&project).unwrap_or(path);
                path.display().to_string()
            })
            .collect();
        out.note(&format!(
            "Thấy đặc tả AsyncAPI ({}) nhưng s1post chưa đọc được định dạng này nên không nhập",
            names.join(", ")
        ));
    }
    let name = match &args.name {
        Some(name) => find::normal(name),
        None => workspace::folder_title(&project),
    };
    if name.is_empty() {
        return Err(Fail::usage("workspace phải có tên").into());
    }
    let root = Git::repo_of(&project).unwrap_or_else(|| project.clone());
    let note_file = note::file(&root);

    if args.dry_run {
        let wants_note = args.agent_note || args.yes_to_note();
        let json = json!({
            "dryRun": true,
            "workspace": target.display().to_string(),
            "created": existing.is_none(),
            "spec": spec.as_ref().map(|spec| spec.display().to_string()),
            "agentNote": wants_note.then(|| note_file.display().to_string()),
        });
        out.emit(&json, || {
            let mut lines = vec![match existing {
                Some(_) => format!("Đã có workspace ở {}", target.display()),
                None => format!("Sẽ tạo workspace \"{name}\" ở {}", target.display()),
            }];
            if let Some(spec) = &spec {
                lines.push(format!("Sẽ nhập {}", spec.display()));
            }
            if wants_note {
                lines.push(format!("Sẽ ghi chỉ dẫn vào {}", note_file.display()));
            }
            lines.push("Chưa ghi gì. Bỏ --dry-run để làm".to_owned());
            lines.join("\n")
        })?;
        return Ok(0);
    }

    let files = match &existing {
        Some(root) => Workspace::open(root).with_context(|| root.display().to_string())?,
        None => workspace::start(&target, &name)?,
    };
    let mut opened = Space::of(files);
    let imported = match &spec {
        Some(spec) => import::quietly(&mut opened, &spec.display().to_string())
            .await
            .with_context(|| {
                format!(
                    "đã tạo workspace ở {} nhưng không nhập được đặc tả",
                    target.display()
                )
            })?,
        None => vec![],
    };
    let wrote = wants_note(args, out, &note_file).await?;
    if wrote {
        note::write(&note_file, &root, opened.files.root())?;
    }

    let target = real(opened.files.root()).display().to_string();
    let json = json!({
        "workspace": target,
        "created": existing.is_none(),
        "spec": spec.as_ref().map(|spec| spec.display().to_string()),
        "imported": imported,
        "agentNote": wrote.then(|| note_file.display().to_string()),
    });
    out.emit(&json, || {
        let mut lines = vec![match existing {
            Some(_) => format!("Workspace đã có sẵn ở {target}"),
            None => format!("Đã tạo workspace \"{name}\" ở {target}"),
        }];
        if let Some(spec) = &spec {
            lines.push(format!("Đã nhập {}", spec.display()));
        }
        if wrote {
            lines.push(format!("Đã ghi chỉ dẫn vào {}", note_file.display()));
        }
        lines.join("\n")
    })?;
    if !wrote && !args.no_agent_note && !note::has(&note_file) {
        out.note("Thêm --agent-note để ghi chỉ dẫn cho coding agent");
    }
    Ok(0)
}

impl InitArgs {
    /// `--yes` là đồng ý trước cả việc ghi chỉ dẫn.
    fn yes_to_note(&self) -> bool {
        self.common.yes && !self.no_agent_note
    }
}

async fn wants_note(args: &InitArgs, out: &Out, file: &Path) -> Result<bool> {
    if args.no_agent_note {
        return Ok(false);
    }
    if args.agent_note || args.yes_to_note() {
        return Ok(true);
    }
    if out.json || !io::stdin().is_terminal() || note::has(file) {
        return Ok(false);
    }
    let question = format!(
        "Ghi vài dòng chỉ dẫn cho coding agent vào {}? [c/K] ",
        file.display()
    );
    let answer = line(&question).await;
    Ok(matches!(answer, Answer::Typed(text) if ["c", "có", "y", "yes"].contains(&text.trim())))
}

/// Workspace đang có ở thư mục này, hoặc trong `s1post/` của nó.
fn existing(project: &Path) -> Option<PathBuf> {
    let both = [project.to_owned(), project.join(HOME_IN_REPO)];
    both.into_iter().find(|dir| Workspace::is_workspace(dir))
}

/// Thư mục chưa có gì ngoài những file ẩn, ví dụ `.git`.
fn is_bare(dir: &Path) -> bool {
    let visible = |entry: fs::DirEntry| !entry.file_name().to_string_lossy().starts_with('.');
    dir.read_dir()
        .map_or(true, |entries| !entries.flatten().any(visible))
}

/// File đặc tả duy nhất trong dự án. Thấy nhiều thì người dùng phải chọn. `unread` nhận những đặc tả
/// thấy được mà chưa nhập được.
fn only_spec(project: &Path, unread: &mut Vec<PathBuf>) -> Result<Option<PathBuf>> {
    let mut found = vec![];
    specs(project, 0, &mut found);
    found.sort();
    let (events, mut found): (Vec<_>, Vec<_>) = found
        .into_iter()
        .partition(|path| declares(path, &["asyncapi"]));
    unread.extend(events);
    match found.len() {
        0 => Ok(None),
        1 => Ok(found.pop()),
        _ => {
            let shown: Vec<_> = found
                .iter()
                .map(|path| {
                    let path = path.strip_prefix(project).unwrap_or(path);
                    format!("  {}", path.display())
                })
                .collect();
            let mut fail = Fail::new(
                Code::Ambiguous,
                format!(
                    "thấy nhiều file đặc tả, chọn một bằng --spec <FILE> hoặc thêm --no-spec:\n{}",
                    shown.join("\n")
                ),
            );
            let matches = found.iter().map(|path| json!(path.display().to_string()));
            fail.matches = matches.collect();
            Err(fail.into())
        }
    }
}

fn specs(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = dir.read_dir() else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // Không đi theo liên kết, kẻo vòng lại hay ra ngoài dự án.
        if name.starts_with('.') || kind.is_symlink() {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() {
            if depth < DEPTH && !SKIPPED.contains(&name.as_str()) {
                specs(&path, depth + 1, found);
            }
        } else if is_spec(&path) {
            found.push(path);
        }
    }
}

fn is_spec(path: &Path) -> bool {
    let extension = path.extension().and_then(|end| end.to_str());
    let extension = extension.unwrap_or_default();
    ["raml", "wsdl"]
        .iter()
        .any(|one| extension.eq_ignore_ascii_case(one))
        || declares(path, &["openapi", "swagger", "asyncapi"])
}

/// File YAML hay JSON có khai một trong các khóa này ở cấp ngoài cùng.
fn declares(path: &Path, words: &[&str]) -> bool {
    let extension = path.extension().and_then(|end| end.to_str());
    let extension = extension.unwrap_or_default().to_ascii_lowercase();
    if !matches!(extension.as_str(), "yaml" | "yml" | "json") {
        return false;
    }
    let mut head = vec![];
    let read = fs::File::open(path).and_then(|file| file.take(HEAD).read_to_end(&mut head));
    if read.is_err() {
        return false;
    }
    let head = String::from_utf8_lossy(&head);
    let names = |line: &str| {
        let line = line.trim_start_matches(['{', ' ', '\t', '"', '\u{feff}']);
        words.iter().any(|word| {
            line.strip_prefix(word)
                .is_some_and(|rest| rest.trim_start_matches('"').trim_start().starts_with(':'))
        })
    };
    head.lines()
        .any(|line| !line.starts_with([' ', '\t']) && names(line))
        || (extension == "json" && head.split(['{', ',']).any(names))
}

pub fn status(args: &StatusArgs, chosen: Option<&str>, out: &Out) -> Result<u8> {
    let here = env::current_dir().context("không biết đang đứng ở thư mục nào")?;
    let dir = args.dir.as_deref().map_or(here, Path::to_owned);
    if !dir.is_dir() {
        return Err(Fail::usage(format!("{} không phải thư mục", dir.display())).into());
    }
    let dir = real(&dir);
    let opened = match chosen {
        Some(chosen) => Some(space::open(Some(chosen), None)?),
        None => match space::root_from(&dir) {
            Some(root) => {
                let files = Workspace::open(&root).with_context(|| root.display().to_string())?;
                Some(Space::of(files))
            }
            None => None,
        },
    };
    let shown = match &opened {
        Some(space) => Some(json!({
            "name": space.files.manifest().name,
            "path": real(space.files.root()).display().to_string(),
            "listed": workspace::is_listed(space)?,
            "counts": workspace::counts(&space.files),
        })),
        None => None,
    };
    let repo = Git::repo_of(&dir);
    let root = repo.clone().unwrap_or_else(|| dir.clone());
    let notes: Vec<String> = note::candidates(&root)
        .into_iter()
        .filter(|file| note::has(file))
        .map(|file| file.display().to_string())
        .collect();
    let has_app = vault::open()?.is_some();
    let version = env!("CARGO_PKG_VERSION");
    let json = json!({
        "version": version,
        "initialized": opened.is_some(),
        "workspace": shown,
        "git": repo.is_some(),
        "appData": has_app,
        "agentNotes": notes,
    });
    out.emit(&json, || {
        let mut lines = vec![format!("s1post {version}")];
        match &shown {
            Some(Value::Object(one)) => {
                let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
                lines.push(format!("Workspace \"{}\" ở {}", text("name"), text("path")));
                let counts = &one["counts"];
                lines.push(format!(
                    "  {} collection, {} request, {} environment",
                    counts["collections"], counts["requests"], counts["environments"]
                ));
                let listed = match one["listed"].as_bool() {
                    Some(true) => "  Có trong danh sách của app",
                    _ => "  Chưa có trong danh sách của app, thêm bằng s1post workspace add",
                };
                lines.push(listed.to_owned());
            }
            _ => lines.push("Chưa có workspace ở đây, tạo bằng s1post init".to_owned()),
        }
        lines.push(match notes.as_slice() {
            [] => "Chưa có chỉ dẫn cho coding agent, ghi bằng s1post init --agent-note".to_owned(),
            files => format!("Chỉ dẫn cho coding agent: {}", files.join(", ")),
        });
        lines.join("\n")
    })?;
    Ok(0)
}
