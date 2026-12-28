//! Picks where each report goes, then writes them.

use std::{
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Error, Result, bail};

use super::{RunRecord, har, html, json, junit, ndjson::Lines};
use crate::{
    args::{ReporterKind, RunArgs},
    masks::Masks,
    output::{self, Access, Place, Written, numbered},
};

/// Where a report goes when the user names only its format.
const FOLDER: &str = "s1post-reports";

/// Anything longer and some file systems cannot create the file.
const LONGEST_NAME: usize = 120;

#[derive(Debug)]
pub struct Files(Vec<Target>);

#[derive(Clone, Debug, PartialEq)]
struct Target {
    kind: ReporterKind,
    path: PathBuf,
    /// File name chosen by the program.
    is_ours: bool,
}

impl Target {
    fn is_stdout(&self) -> bool {
        self.path == Path::new("-")
    }
}

impl Files {
    /// `stem` is the file name without extension, used when the user gives no name.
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
        let mut targets: Vec<_> = named
            .map(|(kind, given)| {
                let path = output::inside(&given, &format!("{stem}.{}", extension(kind)));
                Target {
                    kind,
                    is_ours: path != given,
                    path,
                }
            })
            .collect();
        for &kind in &args.reporters {
            if kind != ReporterKind::Cli && !targets.iter().any(|target| target.kind == kind) {
                let path = Path::new(FOLDER).join(format!("{stem}.{}", extension(kind)));
                targets.push(Target {
                    kind,
                    path,
                    is_ours: true,
                });
            }
        }
        if targets
            .iter()
            .any(|target| target.kind == ReporterKind::Cli)
        {
            bail!("the cli report only prints to the screen and cannot be written to a file");
        }
        if targets.iter().filter(|target| target.is_stdout()).count() > 1 {
            bail!("only one report can be printed to stdout");
        }
        Ok(Self(targets))
    }

    pub fn uses_stdout(&self) -> bool {
        self.0.iter().any(Target::is_stdout)
    }

    /// Whether some report needs every response kept until the end.
    pub fn needs_records(&self) -> bool {
        self.0
            .iter()
            .any(|target| target.kind != ReporterKind::Ndjson)
    }

    /// Every file that will be written when running this many collections.
    pub fn places(&self, collections: usize) -> Vec<Place<'static>> {
        let files = self.0.iter().filter(|target| !target.is_stdout());
        let named = files.flat_map(|target| {
            let count = if target.kind == ReporterKind::Json {
                collections
            } else {
                1
            };
            (1..=count).map(|number| Place {
                name: format!("{} report", target.kind.name()),
                path: numbered(&target.path, number),
                is_ours: target.is_ours,
                may_replace: vec![],
            })
        });
        named.collect()
    }

    /// Opens the reports written as the run goes.
    pub fn lines(&mut self, masks: &Masks) -> Result<Vec<Arc<Lines>>> {
        let targets = self
            .0
            .iter_mut()
            .filter(|target| target.kind == ReporterKind::Ndjson);
        targets
            .map(|target| {
                if target.is_ours {
                    target.path = output::reserve(&target.path, 1, access(masks))?;
                }
                let out: Box<dyn Write + Send> = if target.is_stdout() {
                    Box::new(io::stdout())
                } else {
                    Box::new(output::create(&target.path, access(masks))?)
                };
                Ok(Arc::new(Lines::new(out, masks.clone())))
            })
            .collect()
    }

    /// Writes the remaining reports. Returns every file written, including those written along the way.
    pub fn write(&self, runs: &[RunRecord], masks: &Masks) -> Written {
        let mut written = Written::default();
        for target in &self.0 {
            // Newman's format holds only one collection.
            let contents: Vec<Fill<'_>> = match target.kind {
                ReporterKind::Json => {
                    let one = |run| {
                        Box::new(move |out: &mut dyn Write| json::write(run, masks, out))
                            as Fill<'_>
                    };
                    runs.iter().map(one).collect()
                }
                ReporterKind::Junit => vec![text(junit::write(runs, masks))],
                ReporterKind::Html => vec![text(html::write(runs, masks))],
                ReporterKind::Har => vec![text(har::write(runs, masks).to_string())],
                ReporterKind::Cli => vec![],
                ReporterKind::Ndjson => {
                    if !target.is_stdout() {
                        written.add(Ok(target.path.clone()));
                    }
                    continue;
                }
            };
            for (index, fill) in contents.into_iter().enumerate() {
                if target.is_stdout() {
                    let mut out = BufWriter::new(io::stdout());
                    let printed = fill(&mut out)
                        .and_then(|()| writeln!(out))
                        .and_then(|()| out.flush());
                    // The reading program may have closed the pipe, for example when piping into head.
                    if let Err(error) = printed
                        && error.kind() != io::ErrorKind::BrokenPipe
                    {
                        let what =
                            format!("cannot write the {} report to stdout", target.kind.name());
                        written.errors.push(Error::new(error).context(what));
                    }
                    continue;
                }
                let access = access(masks);
                written.add(if target.is_ours {
                    output::save_new(&target.path, index + 1, access, fill)
                } else {
                    let path = numbered(&target.path, index + 1);
                    output::save_with(&path, access, fill).map(|()| path)
                });
            }
        }
        written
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

/// Writes the content of one report.
type Fill<'a> = Box<dyn FnOnce(&mut dyn Write) -> io::Result<()> + 'a>;

fn text(content: String) -> Fill<'static> {
    Box::new(move |out| out.write_all(content.as_bytes()))
}

/// The user asked to see secrets, so the report holds real secrets.
pub fn access(masks: &Masks) -> Access {
    if masks.shows_all() {
        Access::Private
    } else {
        Access::Shared
    }
}

/// Collection name without the characters that do not belong in a file name.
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
    use std::fs;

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
            _ => unreachable!(),
        }
    }

    fn chosen(flags: &[&str]) -> Vec<String> {
        let files = Files::choose(&args(flags), "name").unwrap();
        files
            .0
            .iter()
            .map(|target| target.path.display().to_string())
            .collect()
    }

    fn refused(flags: &[&str]) -> String {
        Files::choose(&args(flags), "name").unwrap_err().to_string()
    }

    #[test]
    fn each_kind_asked_for_gets_a_file() {
        assert!(chosen(&[]).is_empty());
        assert_eq!(
            chosen(&["-r", "cli,json,junit,html,har,ndjson"]),
            [
                "s1post-reports/name.json",
                "s1post-reports/name.xml",
                "s1post-reports/name.html",
                "s1post-reports/name.har",
                "s1post-reports/name.ndjson",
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
            ["a.json", "b.json", "s1post-reports/name.html"]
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
            "the cli report only prints to the screen and cannot be written to a file"
        );
        assert_eq!(
            refused(&["--report", "json=-", "--report", "junit=-"]),
            "only one report can be printed to stdout"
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
        let path = |name: &str| dir.path().join("a/b").join(name);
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
        let mut files = Files::choose(&args(&flags), "x").unwrap();
        assert!(files.needs_records() && !files.uses_stdout());
        output::check(&files.places(2), &[]).unwrap();

        let masks = Masks::new(Redactor::new());
        let lines = files.lines(&masks).unwrap();
        for event in sample::events() {
            lines.iter().for_each(|lines| lines.on(&event));
        }
        let runs = [sample::run_record(), sample::run_record()];
        let written = files.write(&runs, &masks);
        assert!(written.errors.is_empty());
        assert_eq!(
            written.files,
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
}
