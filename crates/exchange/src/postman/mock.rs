//! A Postman mock folder (`config.yaml` next to `.js` files) into an s1post mock.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use s1post_store::{MockAnswers, MockDoc, MockHelper, MockScenario, is_mock_helper};
use serde_json::{Map, Value};

use crate::{Unreadable, yaml};

const CONFIG: &str = "config.yaml";
/// Copy at most this much of each file, the size `require` can read.
const LARGEST: u64 = 16 << 20;
/// A mock folder holds no more files than this, or it was probably pointed at a whole project.
const MOST_FILES: usize = 500;

#[derive(Debug)]
pub struct PostmanMock {
    pub doc: MockDoc,
    /// Files that have to be copied along verbatim, paths relative to the mock folder.
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// What could not be converted.
    pub warnings: Vec<String>,
}

fn refused(message: impl Into<String>) -> Unreadable {
    Unreadable::new(message)
}

/// Regular files inside `home`; anything reaching outside through a symlink or `..` counts as absent.
fn inside(home: &Path, name: &str) -> Option<PathBuf> {
    let relative = Path::new(name);
    let stays = relative
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    let path = home.join(relative).canonicalize().ok()?;
    (stays && path.starts_with(home.canonicalize().ok()?) && path.is_file()).then_some(path)
}

fn text(home: &Path, name: &str) -> Option<String> {
    let path = inside(home, name)?;
    let small = fs::metadata(&path).is_ok_and(|meta| meta.len() <= LARGEST);
    small.then(|| fs::read_to_string(path).ok()).flatten()
}

/// Every regular file in the folder, by relative path, not following symlinks.
fn listed(home: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    let mut dirs = vec![PathBuf::new()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(home.join(&dir)) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') || name == "node_modules" {
                continue;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => dirs.push(dir.join(name)),
                Ok(kind) if kind.is_file() && found.len() < MOST_FILES => {
                    found.push(dir.join(name))
                }
                _ => {}
            }
        }
    }
    found.sort();
    found
}

/// A name usable in a header and as a file name.
fn scenario_name(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    let kept = lower.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    let joined = kept
        .filter(|one| !one.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if joined.is_empty() {
        "scenario".into()
    } else {
        joined
    }
}

fn one_mock(home: &Path) -> Result<PostmanMock, Unreadable> {
    let folder = home
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let config = text(home, CONFIG)
        .ok_or_else(|| refused(format!("“{folder}” has no readable config.yaml")))?;
    let config: Map<String, Value> = yaml::parse(config.as_bytes())?;
    let mut warnings = vec![];
    let mut doc = MockDoc {
        name: folder,
        answers: MockAnswers::Code,
        scenarios: vec![],
        helpers: Some(vec![]),
        ..MockDoc::default()
    };
    let mut main = None;
    let mut scenarios = vec![];
    for (key, value) in config {
        match key.as_str() {
            "version" => {}
            "name" => {
                if let Some(name) = value.as_str().filter(|name| !name.trim().is_empty()) {
                    name.clone_into(&mut doc.name);
                }
            }
            "port" => match value.as_u64().and_then(|port| u16::try_from(port).ok()) {
                Some(port) => doc.port = port,
                None => warnings.push(format!(
                    "port {value} is not a port number, so {} is used",
                    doc.port
                )),
            },
            // Not used yet, but kept so it is not lost on save.
            "origin" | "interceptRequests" => {
                doc.extra.insert(key, value);
            }
            "mockSrc" => main = value.as_str().map(str::to_owned),
            "maxRequestBodySize" => {
                doc.max_body = match value {
                    Value::Number(bytes) => Some(bytes.to_string()),
                    Value::String(size) => Some(size),
                    _ => None,
                };
            }
            "scenarios" => scenarios = value.as_array().cloned().unwrap_or_default(),
            _ => warnings.push(format!("could not convert `{key}` in config.yaml")),
        }
    }
    if scenarios.is_empty() {
        let source = main.clone().unwrap_or_else(|| "default.js".into());
        let mut only = Map::new();
        only.insert("name".into(), "default".into());
        only.insert("implementation".into(), source.into());
        only.insert("default".into(), true.into());
        scenarios.push(only.into());
    }
    let mut used = vec![];
    for scenario in &scenarios {
        let written = scenario
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("default");
        let mut name = scenario_name(written);
        let base = name.clone();
        let mut number = 2;
        while doc.scenarios.iter().any(|one| one.name == name) {
            name = format!("{base}-{number}");
            number += 1;
        }
        if name != written {
            warnings.push(format!("scenario “{written}” was renamed to “{name}”"));
        }
        for key in scenario
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, _)| key)
        {
            if !matches!(
                key.as_str(),
                "name" | "implementation" | "src" | "mockSrc" | "default"
            ) {
                warnings.push(format!("scenario “{name}”: could not convert `{key}`"));
            }
        }
        let source = ["implementation", "src", "mockSrc"]
            .iter()
            .find_map(|key| scenario.get(*key)?.as_str())
            .map(str::to_owned)
            .or_else(|| main.clone())
            .unwrap_or_else(|| format!("{written}.js"));
        let source = source.strip_prefix("./").unwrap_or(&source).to_owned();
        let code = text(home, &source);
        if code.is_none() {
            warnings.push(format!(
                "scenario “{name}”: could not read `{source}` in the mock folder"
            ));
        }
        used.push(PathBuf::from(&source));
        doc.scenarios.push(MockScenario {
            default: scenario
                .get("default")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            name,
            code,
            ..MockScenario::default()
        });
    }
    let files = beside(home, &used, &mut doc, &mut warnings);
    Ok(PostmanMock {
        doc,
        files,
        warnings,
    })
}

/// Files next to the scenarios: `lib/*.js` become shared files, `.js` files with unusual names or places and data
/// files are copied verbatim.
fn beside(
    home: &Path,
    used: &[PathBuf],
    doc: &mut MockDoc,
    warnings: &mut Vec<String>,
) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = vec![];
    for path in listed(home) {
        let shown = path.to_string_lossy().into_owned();
        let extension = path
            .extension()
            .and_then(|end| end.to_str())
            .unwrap_or_default();
        if used.contains(&path) || shown == CONFIG {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let parent = path.parent().unwrap_or(Path::new(""));
        match extension {
            "js" if parent == Path::new("lib") && is_mock_helper(stem) => {
                if let (Some(code), Some(helpers)) = (text(home, &shown), &mut doc.helpers) {
                    helpers.push(MockHelper {
                        name: stem.to_owned(),
                        code,
                    });
                }
            }
            // A `.js` file next to the scenarios becomes one more scenario, and `require`ing it still works.
            "js" if parent == Path::new("") && scenario_name(stem) == stem => {
                if doc.scenarios.iter().any(|one| one.name == stem) {
                    warnings.push(format!(
                        "did not copy `{shown}` because it has the same file name as scenario “{stem}”"
                    ));
                    continue;
                }
                let code = text(home, &shown);
                doc.scenarios.push(MockScenario {
                    name: stem.to_owned(),
                    code,
                    ..MockScenario::default()
                });
            }
            "js" | "json" | "csv" => {
                match inside(home, &shown).and_then(|path| fs::read(path).ok()) {
                    Some(bytes) if bytes.len() as u64 <= LARGEST => files.push((path, bytes)),
                    _ => warnings.push(format!(
                        "did not copy `{shown}` because it is larger than 16 MB"
                    )),
                }
            }
            _ => warnings.push(format!("did not copy `{shown}`")),
        }
    }
    files
}

/// `dir` is the folder of one mock, or a folder of several such folders (`postman/mocks`).
pub fn postman_mocks(dir: &Path) -> Result<Vec<PostmanMock>, Unreadable> {
    if dir.join(CONFIG).is_file() {
        return Ok(vec![one_mock(dir)?]);
    }
    let mut homes: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|_| refused("could not read this folder"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| path.join(CONFIG).is_file())
        .collect();
    homes.sort();
    if homes.is_empty() {
        return Err(refused(
            "no Postman mock found here: each mock is a folder with a config.yaml",
        ));
    }
    homes.iter().map(|home| one_mock(home)).collect()
}
