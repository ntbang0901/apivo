//! Thư mục mock của Postman (`config.yaml` cạnh các file `.js`) thành mock của s1post.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use s1post_store::{MockAnswers, MockDoc, MockHelper, MockScenario, is_mock_helper};
use serde_json::{Map, Value};

use crate::{Unreadable, yaml};

const CONFIG: &str = "config.yaml";
/// Mỗi file chép theo tối đa chừng này, bằng mức `require` đọc được.
const LARGEST: u64 = 16 << 20;
/// Thư mục mock không lớn hơn chừng này file, kẻo trỏ nhầm vào cả một dự án.
const MOST_FILES: usize = 500;

#[derive(Debug)]
pub struct PostmanMock {
    pub doc: MockDoc,
    /// File phải chép nguyên theo, đường dẫn tính từ thư mục của mock.
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// Những gì không chuyển được.
    pub warnings: Vec<String>,
}

fn refused(message: impl Into<String>) -> Unreadable {
    Unreadable::new(message)
}

/// File thường nằm trong `home`, đi qua symlink hay `..` ra ngoài thì coi như không có.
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

/// Mọi file thường trong thư mục, đường dẫn tương đối, không đi qua symlink.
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

/// Tên đi được trong header và làm tên file.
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
        .ok_or_else(|| refused(format!("«{folder}» không có config.yaml đọc được")))?;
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
                    "port {value} không phải số cổng nên lấy {}",
                    doc.port
                )),
            },
            // Chưa dùng, nhưng giữ để không mất khi lưu.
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
            _ => warnings.push(format!("chưa chuyển được mục `{key}` trong config.yaml")),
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
            warnings.push(format!("kịch bản «{written}» đổi tên thành «{name}»"));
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
                warnings.push(format!("kịch bản «{name}»: chưa chuyển được mục `{key}`"));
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
                "kịch bản «{name}»: không đọc được `{source}` trong thư mục mock"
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

/// File cạnh các kịch bản: `lib/*.js` thành file dùng chung, `.js` có tên hay chỗ nằm khác thường và file dữ
/// liệu thì chép nguyên.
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
            // File `.js` cạnh các kịch bản thành một kịch bản nữa, và `require` nó vẫn chạy.
            "js" if parent == Path::new("") && scenario_name(stem) == stem => {
                if doc.scenarios.iter().any(|one| one.name == stem) {
                    warnings.push(format!(
                        "chưa chép được `{shown}` vì trùng tên file của kịch bản «{stem}»"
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
                    _ => warnings.push(format!("chưa chép được `{shown}` vì lớn hơn 16 MB")),
                }
            }
            _ => warnings.push(format!("chưa chép được `{shown}`")),
        }
    }
    files
}

/// `dir` là thư mục của một mock, hoặc thư mục chứa nhiều thư mục như vậy (`postman/mocks`).
pub fn postman_mocks(dir: &Path) -> Result<Vec<PostmanMock>, Unreadable> {
    if dir.join(CONFIG).is_file() {
        return Ok(vec![one_mock(dir)?]);
    }
    let mut homes: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|_| refused("không đọc được thư mục này"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| path.join(CONFIG).is_file())
        .collect();
    homes.sort();
    if homes.is_empty() {
        return Err(refused(
            "không thấy mock nào của Postman ở đây: mỗi mock là một thư mục có config.yaml",
        ));
    }
    homes.iter().map(|home| one_mock(home)).collect()
}
