//! Đọc file .proto. Mọi file được import tìm trước, để báo đủ những file thiếu trong một lần thay vì
//! dừng ở file đầu tiên.

use std::collections::{HashMap, HashSet, VecDeque};

use protox::file::{File, FileResolver, GoogleFileResolver};

use super::{Problem, Schema};

/// Nơi nơi gọi đưa nội dung file vào. Đường dẫn dùng `/`, là đường đã ghép từ thư mục import và tên file.
pub trait Sources {
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

/// Số cấp thư mục cha được tìm với đường dẫn tuyệt đối.
const OUTSIDE_LEVELS: usize = 6;

macro_rules! bundled {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../protos/", $name)))),*]
    };
}

/// Những file gần như bộ .proto nào cũng import mà ít ai chép về. File cùng tên của người dùng thắng.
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

impl Schema {
    /// `files` và `import_paths` là đường dẫn như `sources` hiểu; `""` là gốc. Import được tìm trong
    /// `import_paths`, rồi thư mục của file import nó, rồi từng thư mục cha.
    pub fn compile(
        sources: &dyn Sources,
        files: &[String],
        import_paths: &[String],
    ) -> Result<Self, Vec<Problem>> {
        let found = Found::gather(sources, files, import_paths)?;
        let names = found.roots;
        let mut compiler = protox::Compiler::with_file_resolver(Gathered(found.texts));
        compiler.include_source_info(true).include_imports(true);
        for name in &names {
            compiler
                .open_file(name)
                .map_err(|error| vec![problem(&error)])?;
        }
        Ok(Self {
            pool: compiler.descriptor_pool(),
            unusable: vec![],
        })
    }
}

/// Lỗi của trình biên dịch viết `tên:dòng:cột: nội dung`.
fn problem(error: &protox::Error) -> Problem {
    // Chỉ bản `Debug` mang chỗ sai.
    let text = format!("{error:?}");
    let mut parts = text.splitn(4, ':');
    let (file, line, column, rest) = (parts.next(), parts.next(), parts.next(), parts.next());
    let number = |part: Option<&str>| part.and_then(|part| part.trim().parse().ok());
    match (number(line), number(column), rest) {
        (Some(line), Some(column), Some(rest)) => Problem {
            file: file.unwrap_or_default().to_owned(),
            line: Some(line),
            column: Some(column),
            text: rest.trim().to_owned(),
            missing: None,
        },
        _ => Problem::about(error.file().unwrap_or_default(), error.to_string()),
    }
}

struct Gathered(HashMap<String, String>);

impl FileResolver for Gathered {
    fn open_file(&self, name: &str) -> Result<File, protox::Error> {
        match self.0.get(name) {
            Some(text) => File::from_source(name, text),
            None => GoogleFileResolver::new().open_file(name),
        }
    }
}

struct Found {
    /// Nội dung theo tên import.
    texts: HashMap<String, String>,
    /// Tên import của các file được chọn.
    roots: Vec<String>,
}

/// Một file đã đọc, chờ xét các import của nó.
struct Pending {
    path: String,
    deps: Vec<String>,
    text: String,
}

impl Found {
    fn gather(
        sources: &dyn Sources,
        files: &[String],
        import_paths: &[String],
    ) -> Result<Self, Vec<Problem>> {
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
        // Đường đã đọc của mỗi tên import.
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
                        text: format!("không tìm thấy file import {dep}"),
                        missing: Some(dep.clone()),
                    });
                }
            }
            read.push(file);
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let mut roots = vec![];
        for path in &chosen {
            let Some(file) = read.iter().find(|file| file.path == *path) else {
                continue;
            };
            // Đã được import dưới tên nào thì phải mở đúng tên đó, không thì khai báo bị trùng.
            let known = resolved.iter().find(|(_, at)| *at == path);
            let name = match known {
                Some((name, _)) => name.clone(),
                None => {
                    let within = search.iter().find_map(|root| under(path, root));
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
        Ok(Self { texts, roots })
    }
}

fn load(sources: &dyn Sources, path: &str) -> Result<Pending, Problem> {
    let data = sources
        .read(path)
        .ok_or_else(|| Problem::about(path, "không đọc được file này"))?;
    parse(path, data)
}

fn parse(path: &str, data: Vec<u8>) -> Result<Pending, Problem> {
    let mut text = String::from_utf8(data)
        .map_err(|_| Problem::about(path, "file không phải chữ UTF-8 nên không phải .proto"))?;
    // Trình biên dịch coi BOM là ký hiệu lạ.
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

/// Bỏ `.`, `..` và gạch chéo thừa, để một file chỉ có một đường.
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

/// `path` tính từ `root`, khi nó nằm trong đó.
fn under<'a>(path: &'a str, root: &str) -> Option<&'a str> {
    match root {
        "" => (!path.starts_with('/')).then_some(path),
        _ => path.strip_prefix(root)?.strip_prefix('/'),
    }
}

/// Thư mục của file rồi từng thư mục cha.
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
