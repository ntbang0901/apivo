//! Chọn nơi ghi cho từng báo cáo, rồi ghi ra.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, bail};

use super::{RunRecord, har, html, json, junit, ndjson::Lines};
use crate::{
    args::{ReporterKind, RunArgs},
    masks::Masks,
};

/// Nơi ghi khi người dùng chỉ nói kiểu báo cáo mà không nói tên file.
const FOLDER: &str = "s1post-reports";

/// Dài hơn nữa thì có hệ thống không tạo được file.
const LONGEST_NAME: usize = 120;

#[derive(Debug)]
pub struct Files(Vec<Target>);

#[derive(Clone, Debug, PartialEq)]
struct Target {
    kind: ReporterKind,
    path: PathBuf,
}

impl Target {
    fn is_stdout(&self) -> bool {
        self.path == Path::new("-")
    }
}

impl Files {
    /// `stem` là tên file không có đuôi, dùng khi người dùng không đặt tên.
    pub fn choose(args: &RunArgs, stem: &str) -> Result<Self> {
        let newman = &args.newman_reports;
        let exported = [
            (ReporterKind::Json, &newman.reporter_json_export),
            (ReporterKind::Junit, &newman.reporter_junit_export),
            (ReporterKind::Html, &newman.reporter_html_export),
            (ReporterKind::Har, &newman.reporter_har_export),
            (ReporterKind::Ndjson, &newman.reporter_ndjson_export),
        ];
        let exported = exported
            .into_iter()
            .filter_map(|(kind, path)| Some((kind, path.clone()?)));
        let named = args.report.iter().cloned().chain(exported);
        let mut targets: Vec<_> = named.map(|(kind, path)| Target { kind, path }).collect();
        for &kind in &args.reporters {
            if kind != ReporterKind::Cli && !targets.iter().any(|target| target.kind == kind) {
                let path = Path::new(FOLDER).join(format!("{stem}.{}", extension(kind)));
                targets.push(Target {
                    kind,
                    path: unused(path),
                });
            }
        }
        if targets
            .iter()
            .any(|target| target.kind == ReporterKind::Cli)
        {
            bail!("báo cáo cli chỉ in ra màn hình, không ghi vào file được");
        }
        if targets.iter().filter(|target| target.is_stdout()).count() > 1 {
            bail!("chỉ một báo cáo được in ra stdout");
        }
        for (at, target) in targets.iter().enumerate() {
            if targets[..at].iter().any(|other| other.path == target.path) {
                bail!("hai báo cáo cùng ghi vào {}", target.path.display());
            }
        }
        Ok(Self(targets))
    }

    pub fn uses_stdout(&self) -> bool {
        self.0.iter().any(Target::is_stdout)
    }

    /// Có báo cáo nào cần giữ lại mọi response tới cuối không.
    pub fn needs_records(&self) -> bool {
        self.0
            .iter()
            .any(|target| target.kind != ReporterKind::Ndjson)
    }

    /// Thử mở trước khi chạy, để không phải chạy xong mới biết là không ghi được.
    pub fn check(&self) -> Result<()> {
        let files = self.0.iter().filter(|target| !target.is_stdout());
        files
            .map(|target| &target.path)
            .try_for_each(|path| check(path))
    }

    /// Mở các báo cáo ghi dần trong lúc chạy.
    pub fn lines(&self, masks: &Masks) -> Result<Vec<Arc<Lines>>> {
        let targets = self
            .0
            .iter()
            .filter(|target| target.kind == ReporterKind::Ndjson);
        targets
            .map(|target| {
                let out: Box<dyn Write + Send> = if target.is_stdout() {
                    Box::new(io::stdout())
                } else {
                    Box::new(
                        File::create(&target.path).with_context(|| cannot_write(&target.path))?,
                    )
                };
                Ok(Arc::new(Lines::new(out, masks.clone())))
            })
            .collect()
    }

    /// Ghi các báo cáo còn lại. Trả về mọi file đã ghi, kể cả file ghi dần.
    pub fn write(&self, runs: &[RunRecord], masks: &Masks) -> Result<Vec<PathBuf>> {
        let mut written = vec![];
        for target in &self.0 {
            let contents = match target.kind {
                // Dạng của Newman chỉ chứa được một collection.
                ReporterKind::Json => {
                    let all = runs.iter().map(|run| json::write(run, masks).to_string());
                    all.collect()
                }
                ReporterKind::Junit => vec![junit::write(runs, masks)],
                ReporterKind::Html => vec![html::write(runs, masks)],
                ReporterKind::Har => vec![har::write(runs, masks).to_string()],
                ReporterKind::Cli => vec![],
                ReporterKind::Ndjson => {
                    written.extend((!target.is_stdout()).then(|| target.path.clone()));
                    continue;
                }
            };
            for (index, content) in contents.iter().enumerate() {
                if target.is_stdout() {
                    // Chương trình đọc có thể đã đóng ống, ví dụ khi nối với head.
                    let _ = writeln!(io::stdout(), "{content}");
                    continue;
                }
                let path = numbered(&target.path, index + 1);
                save(&path, content)?;
                written.push(path);
            }
        }
        Ok(written)
    }
}

fn extension(kind: ReporterKind) -> &'static str {
    match kind {
        ReporterKind::Json => "json",
        ReporterKind::Junit => "xml",
        ReporterKind::Html => "html",
        ReporterKind::Har => "har",
        ReporterKind::Ndjson => "ndjson",
        ReporterKind::Cli => "txt",
    }
}

fn cannot_write(path: &Path) -> String {
    format!("không ghi được {}", path.display())
}

/// Tạo thư mục nếu cần rồi thử mở, giữ nguyên nội dung đang có.
pub fn check(path: &Path) -> Result<()> {
    prepare(path)?;
    let is_new = !path.exists();
    let opened = OpenOptions::new().append(true).create(true).open(path);
    opened.with_context(|| cannot_write(path))?;
    if is_new {
        // Để lại file rỗng thì trông như đã ghi xong, dù lần chạy bị dừng giữa chừng.
        fs::remove_file(path).with_context(|| cannot_write(path))?;
    }
    Ok(())
}

pub fn save(path: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    prepare(path)?;
    fs::write(path, content).with_context(|| cannot_write(path))
}

fn prepare(path: &Path) -> Result<()> {
    match path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        Some(parent) => fs::create_dir_all(parent).with_context(|| cannot_write(path)),
        None => Ok(()),
    }
}

/// `a.json`, rồi `a-2.json`, `a-3.json`.
fn numbered(path: &Path, number: usize) -> PathBuf {
    if number < 2 {
        return path.to_owned();
    }
    let part =
        |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let mut name = format!("{}-{number}", part(path.file_stem()));
    if path.extension().is_some() {
        name = format!("{name}.{}", part(path.extension()));
    }
    path.with_file_name(name)
}

/// Hai lần chạy trong cùng một giây không được đè báo cáo của nhau.
fn unused(path: PathBuf) -> PathBuf {
    let mut candidates = (1..).map(|number| numbered(&path, number));
    candidates
        .find(|path| !path.exists())
        .unwrap_or(path.clone())
}

/// Tên collection sau khi bỏ những ký tự không hợp với tên file.
pub fn clean_name(name: &str) -> String {
    let mut clean = String::new();
    for c in name.chars() {
        let c = if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
            c
        } else {
            '-'
        };
        if clean.len() + c.len_utf8() > LONGEST_NAME {
            break;
        }
        if c != '-' || !clean.ends_with('-') {
            clean.push(c);
        }
    }
    match clean.trim_matches(['-', '.']) {
        "" => "collection".to_owned(),
        clean => clean.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use s1post_runner::{Listener, Redactor};
    use serde_json::Value;

    use super::*;
    use crate::{
        args::{Cli, Command},
        sample,
    };

    fn args(flags: &[&str]) -> RunArgs {
        let all = ["s1post", "run", "c.json"].iter().chain(flags);
        match Cli::try_parse_from(all).unwrap().command {
            Command::Run(args) => *args,
            Command::Send(_) => unreachable!(),
        }
    }

    fn chosen(flags: &[&str]) -> Vec<String> {
        let files = Files::choose(&args(flags), "tên").unwrap();
        files
            .0
            .iter()
            .map(|target| target.path.display().to_string())
            .collect()
    }

    fn refused(flags: &[&str]) -> String {
        Files::choose(&args(flags), "tên").unwrap_err().to_string()
    }

    #[test]
    fn each_kind_asked_for_gets_a_file() {
        assert!(chosen(&[]).is_empty());
        assert_eq!(
            chosen(&["-r", "cli,json,junit,html,har,ndjson"]),
            [
                "s1post-reports/tên.json",
                "s1post-reports/tên.xml",
                "s1post-reports/tên.html",
                "s1post-reports/tên.har",
                "s1post-reports/tên.ndjson",
            ]
        );
        assert_eq!(
            chosen(&[
                "-r",
                "json,html",
                "--report",
                "json=a.json",
                "--report",
                "json=b.json"
            ]),
            ["a.json", "b.json", "s1post-reports/tên.html"]
        );
        assert_eq!(
            chosen(&[
                "-r",
                "junit",
                "--reporter-junit-export",
                "r.xml",
                "--reporter-har-export",
                "h"
            ]),
            ["r.xml", "h"]
        );
    }

    #[test]
    fn impossible_requests_are_refused_before_running() {
        assert_eq!(
            refused(&["--report", "cli=a"]),
            "báo cáo cli chỉ in ra màn hình, không ghi vào file được"
        );
        assert_eq!(
            refused(&["--report", "json=-", "--report", "junit=-"]),
            "chỉ một báo cáo được in ra stdout"
        );
        assert_eq!(
            refused(&["--report", "json=a", "--report", "junit=a"]),
            "hai báo cáo cùng ghi vào a"
        );
    }

    #[test]
    fn file_names_come_from_the_collection() {
        for (name, clean) in [
            ("Cửa hàng (v2) / test", "Cửa-hàng-v2-test"),
            ("../../etc", "etc"),
            ("a.b_c-d", "a.b_c-d"),
            ("  ", "collection"),
            ("???", "collection"),
        ] {
            assert_eq!(clean_name(name), clean, "{name}");
        }
        let long = clean_name(&"ế".repeat(500));
        assert!(long.len() <= LONGEST_NAME && !long.is_empty());
    }

    #[test]
    fn writes_every_kind_and_says_where() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join("con/cháu").join(name);
        let flags: Vec<String> = [
            ("json", "a.json"),
            ("junit", "b.xml"),
            ("html", "c.html"),
            ("har", "d.har"),
            ("ndjson", "e"),
        ]
        .into_iter()
        .flat_map(|(kind, name)| {
            [
                "--report".to_owned(),
                format!("{kind}={}", path(name).display()),
            ]
        })
        .collect();
        let flags: Vec<_> = flags.iter().map(String::as_str).collect();
        let files = Files::choose(&args(&flags), "x").unwrap();
        assert!(files.needs_records() && !files.uses_stdout());
        files.check().unwrap();

        let masks = Masks::new(Redactor::new());
        let lines = files.lines(&masks).unwrap();
        for event in sample::events() {
            lines.iter().for_each(|lines| lines.on(&event));
        }
        let runs = [sample::run_record(), sample::run_record()];
        let written = files.write(&runs, &masks).unwrap();
        assert_eq!(
            written,
            ["a.json", "a-2.json", "b.xml", "c.html", "d.har", "e"].map(path)
        );
        let read = |name: &str| fs::read_to_string(path(name)).unwrap();
        for name in ["a.json", "a-2.json", "d.har"] {
            assert!(serde_json::from_str::<Value>(&read(name)).is_ok(), "{name}");
        }
        assert!(read("b.xml").starts_with("<?xml"));
        assert!(read("c.html").starts_with("<!doctype html>"));
        assert_eq!(read("e").lines().count(), 5);
    }

    #[test]
    fn a_place_that_cannot_be_written_is_found_first() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("file"), "x").unwrap();
        let inside = format!("json={}", dir.path().join("file/a.json").display());
        let files = Files::choose(&args(&["--report", &inside]), "x").unwrap();
        let message = files.check().unwrap_err().to_string();
        assert!(
            message.starts_with("không ghi được") && message.ends_with("file/a.json"),
            "{message}"
        );

        // Thử ghi không được làm mất nội dung đang có.
        let kept = format!("json={}", dir.path().join("file").display());
        Files::choose(&args(&["--report", &kept]), "x")
            .unwrap()
            .check()
            .unwrap();
        assert_eq!(fs::read_to_string(dir.path().join("file")).unwrap(), "x");
    }
}
