//! Finds every imported file before compiling, to report all missing files at once instead of stopping
//! at the first.

use std::collections::{HashMap, HashSet, VecDeque};

use protox::file::{File, FileResolver, GoogleFileResolver};

use super::{Problem, Sources, compile::problem};

/// How many parent folder levels are searched for an absolute path.
const OUTSIDE_LEVELS: usize = 6;

macro_rules! bundled {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../protos/", $name)))),*]
    };
}

/// Files nearly every .proto set imports but few people copy. A user file with the same name wins.
const BUNDLED: &[(&str, &str)] = bundled![
    "google/api/annotations.proto",
    "google/api/client.proto",
    "google/api/field_behavior.proto",
    "google/api/http.proto",
    "google/api/launch_stage.proto",
    "google/api/resource.proto",
    "google/rpc/code.proto",
    "google/rpc/error_details.proto",
    "google/rpc/status.proto",
    "google/type/calendar_period.proto",
    "google/type/color.proto",
    "google/type/date.proto",
    "google/type/datetime.proto",
    "google/type/dayofweek.proto",
    "google/type/decimal.proto",
    "google/type/expr.proto",
    "google/type/fraction.proto",
    "google/type/interval.proto",
    "google/type/latlng.proto",
    "google/type/localized_text.proto",
    "google/type/money.proto",
    "google/type/month.proto",
    "google/type/phone_number.proto",
    "google/type/postal_address.proto",
    "google/type/quaternion.proto",
    "google/type/timeofday.proto",
];

pub(super) struct Found {
    /// Content by import name.
    pub texts: HashMap<String, String>,
    /// Import names of the chosen files.
    pub roots: Vec<String>,
    /// The path read for each import name, for files taken from `sources`.
    pub paths: HashMap<String, String>,
}

/// A file already read, waiting for its imports to be examined.
struct Pending {
    path: String,
    deps: Vec<String>,
    text: String,
}

impl Found {
    /// When files are missing or broken, what could be read is still there, with the list of mistakes.
    pub fn gather(
        sources: &dyn Sources,
        files: &[String],
        import_paths: &[String],
    ) -> (Self, Vec<Problem>) {
        let mut problems = vec![];
        let mut queue = VecDeque::new();
        let chosen: Vec<String> = files.iter().map(|file| normalize(file)).collect();
        for path in &chosen {
            match load(sources, path) {
                Ok(pending) => queue.push_back(pending),
                Err(problem) => problems.push(problem),
            }
        }
        let mut search: Vec<String> = import_paths.iter().map(|path| normalize(path)).collect();
        let fixed = search.len();
        // The path read for each import name.
        let mut resolved: HashMap<String, String> = HashMap::new();
        let mut texts = HashMap::new();
        let mut missed = HashSet::new();
        let mut read = vec![];
        while let Some(file) = queue.pop_front() {
            for dep in &file.deps {
                if resolved.contains_key(dep) || texts.contains_key(dep) || missed.contains(dep) {
                    continue;
                }
                let roots = search[..fixed]
                    .iter()
                    .cloned()
                    .chain(ancestors(&file.path))
                    .chain(search[fixed..].iter().cloned());
                let hit = roots.into_iter().find_map(|root| {
                    let path = join(&root, dep);
                    let data = sources.read(&path)?;
                    Some((root, path, data))
                });
                if let Some((root, path, data)) = hit {
                    if !search.contains(&root) {
                        search.push(root);
                    }
                    match parse(&path, data) {
                        Ok(pending) => {
                            resolved.insert(dep.clone(), path);
                            texts.insert(dep.clone(), pending.text.clone());
                            queue.push_back(pending);
                        }
                        Err(problem) => {
                            missed.insert(dep.clone());
                            problems.push(problem);
                        }
                    }
                } else if let Some((_, text)) = BUNDLED.iter().find(|(name, _)| name == dep) {
                    texts.insert(dep.clone(), (*text).to_owned());
                    queue.push_back(Pending {
                        path: dep.clone(),
                        deps: imports(dep, text).unwrap_or_default(),
                        text: (*text).to_owned(),
                    });
                } else if GoogleFileResolver::new().open_file(dep).is_err() {
                    missed.insert(dep.clone());
                    problems.push(Problem {
                        file: file.path.clone(),
                        line: import_line(&file.text, dep),
                        column: None,
                        text: format!("imported file {dep} was not found"),
                        missing: Some(dep.clone()),
                    });
                }
            }
            read.push(file);
        }
        let mut roots = vec![];
        for path in &chosen {
            let Some(file) = read.iter().find(|file| file.path == *path) else {
                continue;
            };
            // Under whatever name it was imported, it must be opened by that name, or declarations get duplicated.
            let known = resolved.iter().find(|(_, at)| *at == path);
            let name = match known {
                Some((name, _)) => name.clone(),
                None => {
                    // The deepest root gives the shortest name, regardless of the order the roots were found.
                    let within = search
                        .iter()
                        .filter_map(|root| under(path, root))
                        .min_by_key(|name| name.len());
                    let plain = path.rsplit('/').next().unwrap_or(path);
                    let name = within.unwrap_or(plain).to_owned();
                    if texts.contains_key(&name) {
                        path.trim_start_matches('/').to_owned()
                    } else {
                        name
                    }
                }
            };
            texts.insert(name.clone(), file.text.clone());
            resolved.insert(name.clone(), path.clone());
            if !roots.contains(&name) {
                roots.push(name);
            }
        }
        let found = Self {
            texts,
            roots,
            paths: resolved,
        };
        (found, problems)
    }
}

fn load(sources: &dyn Sources, path: &str) -> Result<Pending, Problem> {
    let data = sources
        .read(path)
        .ok_or_else(|| Problem::about(path, "could not read this file"))?;
    parse(path, data)
}

fn parse(path: &str, data: Vec<u8>) -> Result<Pending, Problem> {
    let mut text = String::from_utf8(data)
        .map_err(|_| Problem::about(path, "the file is not UTF-8 text, so it is not a .proto"))?;
    // The compiler treats a BOM as a strange symbol.
    if text.starts_with('\u{feff}') {
        text.drain(..'\u{feff}'.len_utf8());
    }
    let deps = imports(path, &text)?;
    Ok(Pending {
        path: path.to_owned(),
        deps,
        text,
    })
}

fn imports(path: &str, text: &str) -> Result<Vec<String>, Problem> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let file = File::from_source(name, text).map_err(|error| Problem {
        file: path.to_owned(),
        ..problem(&error)
    })?;
    Ok(file.file_descriptor_proto().dependency.clone())
}

fn import_line(text: &str, dep: &str) -> Option<u32> {
    let quoted = [format!("\"{dep}\""), format!("'{dep}'")];
    let at = text.lines().position(|line| {
        line.trim_start().starts_with("import") && quoted.iter().any(|name| line.contains(name))
    })?;
    u32::try_from(at + 1).ok()
}

/// Removes `.`, `..` and extra slashes, so a file has only one path.
fn normalize(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut parts: Vec<&str> = vec![];
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let joined = parts.join("/");
    if path.starts_with('/') {
        format!("/{joined}")
    } else {
        joined
    }
}

fn join(root: &str, name: &str) -> String {
    match root {
        "" => normalize(name),
        _ => normalize(&format!("{root}/{name}")),
    }
}

/// `path` relative to `root`, when it is inside it.
fn under<'a>(path: &'a str, root: &str) -> Option<&'a str> {
    match root {
        "" => (!path.starts_with('/')).then_some(path),
        _ => path.strip_prefix(root)?.strip_prefix('/'),
    }
}

/// The file's folder, then each parent folder.
fn ancestors(path: &str) -> Vec<String> {
    let mut found = vec![];
    let mut rest = path;
    while let Some((dir, _)) = rest.rsplit_once('/') {
        found.push(dir.to_owned());
        rest = dir;
    }
    if path.starts_with('/') {
        found.truncate(OUTSIDE_LEVELS);
    } else {
        found.push(String::new());
    }
    found
}
