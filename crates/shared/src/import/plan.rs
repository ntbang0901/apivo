//! Bản kế hoạch: từng file đã đọc được gì, chưa động tới workspace.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use s1post_exchange::{Bundle, Chosen, DOTENV, Format, Source, Unreadable};
use s1post_store::{Doc, EnvironmentDoc, VariableDoc};
use serde_json::{Map, Value};

use super::{
    Stop, diagnose, doc_mut,
    files::{FileSet, Near, base_of},
    formats,
    gather::{Found, Gathered, explain},
};
use crate::Error;

pub struct Plan {
    pub space: String,
    pub rows: Vec<Arc<Row>>,
    /// File trong thư mục mà không định dạng nào nhận.
    pub ignored: Vec<String>,
    /// Tên biến của mọi môi trường đang có trong workspace.
    environment_variables: BTreeSet<String>,
}

/// Một dòng trong danh sách nhập.
pub struct Row {
    pub id: String,
    pub name: String,
    pub format: Option<&'static dyn Format>,
    pub options: Map<String, Value>,
    pub outcome: Result<Bundle, Unreadable>,
    /// File `.env` mà collection cạnh nó đã giữ mọi biến: tên collection đó.
    pub covered_by: Option<String>,
    origin: Option<Origin>,
}

/// Đọc theo định dạng nào, với những lựa chọn nào.
type ReadAs = (&'static dyn Format, Map<String, Value>);

#[derive(Clone)]
struct Origin {
    set: Arc<FileSet>,
    path: String,
}

impl Row {
    pub fn is_dotenv(&self) -> bool {
        self.format.is_some_and(|format| format.id() == DOTENV)
    }

    pub fn disk_path(&self) -> Option<PathBuf> {
        let origin = self.origin.as_ref()?;
        origin.set.disk_path(&origin.path)
    }

    fn environments(&self) -> &[EnvironmentDoc] {
        let bundle = self.outcome.as_ref();
        bundle.map_or(&[], |bundle| &bundle.environments)
    }

    fn environment_variables(&self) -> impl Iterator<Item = &str> {
        let variables = self.environments().iter().flat_map(|doc| &doc.variables);
        variables.map(|one| &*one.name)
    }

    /// Collection có một biến bí mật mang tên như vậy.
    fn hides_under(&self, is_taken: impl Fn(&str) -> bool) -> bool {
        let is_known = |one: &VariableDoc| one.secret && is_taken(&one.name);
        let bundle = self.outcome.as_ref().ok();
        let collections = bundle.into_iter().flat_map(|bundle| &bundle.collections);
        collections.into_iter().any(|tree| match tree.doc.as_ref() {
            Doc::Collection(doc) => doc.variables.iter().any(is_known),
            _ => false,
        })
    }

    /// Collection đi cùng các môi trường, không có thì thư mục chứa file.
    fn owner(&self) -> &str {
        let bundle = self.outcome.as_ref().ok();
        let collection = bundle.and_then(|bundle| bundle.collections.first());
        collection.map_or_else(
            || self.name.rsplit('/').nth(1).unwrap_or(&self.name),
            |tree| tree.doc.name(),
        )
    }
}

impl Plan {
    /// `before` là bản cũ của cùng lần nhập. File nào vẫn còn thì giữ cách đọc đã chọn.
    /// `environment_variables` là tên các biến môi trường workspace đang có.
    pub fn read(
        space: String,
        environment_variables: BTreeSet<String>,
        gathered: Vec<Found>,
        before: Option<&Self>,
        stop: &Stop,
    ) -> Result<Self, Error> {
        let mut plan = Self {
            space,
            rows: vec![],
            ignored: vec![],
            environment_variables,
        };
        for (index, one) in gathered {
            match one {
                Gathered::Failed { name, message } => plan.rows.push(Arc::new(Row {
                    id: index.to_string(),
                    name,
                    format: None,
                    options: Map::new(),
                    outcome: Err(Unreadable::new(message)),
                    covered_by: None,
                    origin: None,
                })),
                Gathered::Set(set) => plan.read_set(index, &Arc::new(set), before, stop)?,
            }
        }
        plan.avoid_environments(stop)?;
        Ok(plan)
    }

    /// Môi trường có thể nằm ở file khác của cùng lần nhập, nên đọc hết mới biết đủ tên. Dòng nào lỡ đặt tên
    /// cho bí mật trùng với một biến môi trường thì đọc lại, kẻo giá trị của môi trường được gửi thay nó.
    fn avoid_environments(&mut self, stop: &Stop) -> Result<(), Error> {
        // Mỗi tên biến môi trường nằm ở bao nhiêu dòng.
        let mut holders: HashMap<String, usize> = HashMap::new();
        for row in &self.rows {
            for name in row.environment_variables().collect::<HashSet<_>>() {
                *holders.entry(name.to_owned()).or_default() += 1;
            }
        }
        for index in 0..self.rows.len() {
            if stop.is_stopped() {
                return Err(Error::refused("đã hủy"));
            }
            let row = &self.rows[index];
            let own: HashSet<&str> = row.environment_variables().collect();
            let is_elsewhere = |name: &str| {
                let count = holders.get(name).copied().unwrap_or_default();
                count > usize::from(own.contains(name))
                    && !self.environment_variables.contains(name)
            };
            if !row.hides_under(is_elsewhere) {
                continue;
            }
            let (Some(origin), Some(format)) = (row.origin.clone(), row.format) else {
                continue;
            };
            let chosen = Some((format, row.options.clone()));
            let names = self.names_around(&row.id);
            let again = read_file(row.id.clone(), origin, chosen, &names);
            if let Some((again, _)) = again {
                self.rows[index] = Arc::new(again);
            }
        }
        Ok(())
    }

    /// Tên các biến môi trường có thể đè lên biến của dòng `id`: của workspace và của những dòng khác.
    /// Môi trường nằm cùng file thì bộ đọc file đó tự biết, vì có loại file cố ý để môi trường đè lên.
    fn names_around(&self, id: &str) -> BTreeSet<String> {
        let others = self.rows.iter().filter(|row| row.id != id);
        let names = others.flat_map(|row| row.environment_variables());
        let known = self.environment_variables.iter().cloned();
        known.chain(names.map(str::to_owned)).collect()
    }

    fn read_set(
        &mut self,
        index: usize,
        set: &Arc<FileSet>,
        before: Option<&Self>,
        stop: &Stop,
    ) -> Result<(), Error> {
        let depth = |path: &str| {
            base_of(path)
                .split('/')
                .filter(|part| !part.is_empty())
                .count()
        };
        let mut paths = set.picked.clone();
        // File mô tả cả một thư mục nằm ở cấp ngoài, nên đọc trước để biết file nào thuộc về nó.
        paths.sort_by_key(|path| depth(path));
        let mut found: Vec<(String, Row)> = vec![];
        let mut used: BTreeSet<String> = BTreeSet::new();
        let mut ignored = set.skipped.clone();
        for path in paths {
            if stop.is_stopped() {
                return Err(Error::refused("đã hủy"));
            }
            if used.contains(&path) {
                continue;
            }
            let id = format!("{index}/{path}");
            let origin = Origin {
                set: set.clone(),
                path: path.clone(),
            };
            let names = &self.environment_variables;
            let Some(first) = read_file(id, origin.clone(), None, names) else {
                ignored.push(path);
                continue;
            };
            let (row, taken) = match before.and_then(|before| before.chosen_for(&first.0)) {
                Some(chosen) => {
                    let id = first.0.id.clone();
                    read_file(id, origin, Some(chosen), names).unwrap_or(first)
                }
                None => first,
            };
            found.push((path.clone(), row));
            used.extend(taken.into_iter().filter(|other| *other != path));
        }
        // Một file đứng trước có thể thuộc về file đứng sau, ví dụ request nằm cạnh file mô tả collection.
        found.retain(|(path, _)| !used.contains(path));
        // Thư mục xếp theo tên file, còn người dùng nhớ thứ tự trong cây.
        found.sort_by_key(|(_, row)| {
            let bundle = row.outcome.as_ref().ok();
            bundle.and_then(|bundle| bundle.order).unwrap_or(i64::MAX)
        });
        ignored.retain(|path| !used.contains(path) && !is_known_leftover(path));
        mark_covered(&mut found);
        self.rows
            .extend(found.into_iter().map(|(_, row)| Arc::new(row)));
        self.ignored.extend(ignored);
        Ok(())
    }

    /// Tên các môi trường của từng dòng. Hai collection mỗi bên một môi trường `Local` thì nhìn tên phải
    /// biết của bên nào.
    pub fn environment_names(&self) -> HashMap<&str, Vec<String>> {
        let mut sources: HashMap<&str, usize> = HashMap::new();
        for row in self.rows.iter().filter(|row| !row.is_dotenv()) {
            let names = row.environments().iter().map(|doc| &*doc.name);
            for name in names.collect::<HashSet<_>>() {
                *sources.entry(name).or_default() += 1;
            }
        }
        let name = |row: &Row, doc: &EnvironmentDoc| {
            // File `.env` thì người dùng tự đặt tên trước khi nhập.
            match !row.is_dotenv() && sources[&*doc.name] > 1 {
                true => format!("{} ({})", doc.name, row.owner()),
                false => doc.name.clone(),
            }
        };
        self.rows
            .iter()
            .map(|row| {
                let docs = row.environments().iter();
                (&*row.id, docs.map(|doc| name(row, doc)).collect())
            })
            .collect()
    }

    fn chosen_for(&self, row: &Row) -> Option<ReadAs> {
        let format = row.format?;
        let is_same = |old: &&Arc<Row>| {
            old.id == row.id
                && old.name == row.name
                && old.format.is_some_and(|old| old.id() == format.id())
        };
        let old = self.rows.iter().find(is_same)?;
        (!old.options.is_empty()).then(|| (format, old.options.clone()))
    }

    /// Đọc lại một file theo lựa chọn mới.
    pub fn reread(&self, file: &str, options: Map<String, Value>) -> Result<Row, Error> {
        let old = self.rows.iter().find(|row| row.id == file);
        let format = old.and_then(|row| row.format).ok_or_else(gone)?;
        self.reread_as(file, format, options)
    }

    /// Đọc lại một file theo một định dạng chỉ định, kể cả file chưa nhận ra.
    pub fn reread_as(
        &self,
        file: &str,
        format: &'static dyn Format,
        options: Map<String, Value>,
    ) -> Result<Row, Error> {
        let old = self.rows.iter().find(|row| row.id == file);
        let old = old.ok_or_else(gone)?;
        let origin = old.origin.clone().ok_or_else(gone)?;
        let chosen = Some((format, options));
        let row = read_file(old.id.clone(), origin, chosen, &self.names_around(file));
        row.map(|(row, _)| row).ok_or_else(gone)
    }

    /// Bản kế hoạch với một dòng được thay.
    pub fn with_row(&self, row: Row) -> Result<Self, Error> {
        let at = self.rows.iter().position(|old| old.id == row.id);
        let mut rows = self.rows.clone();
        rows[at.ok_or_else(gone)?] = Arc::new(row);
        Ok(Self {
            space: self.space.clone(),
            rows,
            ignored: self.ignored.clone(),
            environment_variables: self.environment_variables.clone(),
        })
    }
}

/// Bruno và file `.http` chép giá trị trong `.env` vào biến của collection, nên nhập thêm chính file đó
/// thành môi trường là có hai bản của cùng một bí mật. File còn biến nào khác thì không đánh dấu.
fn mark_covered(found: &mut [(String, Row)]) {
    for index in 0..found.len() {
        let (path, row) = &found[index];
        if !row.is_dotenv() {
            continue;
        }
        let Ok(env) = &row.outcome else { continue };
        let variables: Vec<_> = env
            .environments
            .iter()
            .flat_map(|one| &one.variables)
            .collect();
        let holder = found
            .iter()
            .filter(|(other, row)| base_of(other) == base_of(path) && !row.is_dotenv())
            .filter_map(|(_, row)| row.outcome.as_ref().ok())
            .flat_map(|bundle| &bundle.collections)
            .find(|tree| match tree.doc.as_ref() {
                Doc::Collection(doc) => variables.iter().all(|variable| {
                    let holds = |known: &VariableDoc| {
                        known.name == variable.name && known.value == variable.value
                    };
                    doc.variables.iter().any(holds)
                }),
                _ => false,
            })
            .filter(|_| !variables.is_empty())
            .map(|tree| tree.doc.name().to_owned());
        found[index].1.covered_by = holder;
    }
}

fn gone() -> Error {
    Error::not_found("file này không còn trong lần nhập")
}

/// Mục lục trong bản sao lưu của Postman và file gốc của một workspace: không có gì để nhập, mà báo
/// "bỏ qua" thì người dùng lại tưởng mất dữ liệu.
fn is_known_leftover(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    ["archive.json", "s1post.yaml"].contains(&name)
}

/// `None` khi không nhận ra một file nằm trong thư mục. File được chỉ đích danh thì luôn có một dòng.
fn read_file(
    id: String,
    origin: Origin,
    chosen: Option<ReadAs>,
    environment_variables: &BTreeSet<String>,
) -> Option<(Row, BTreeSet<String>)> {
    let Origin { set, path } = &origin;
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = match (set.label.as_str(), path.as_str()) {
        ("", path) => path.to_owned(),
        (label, path) => format!("{label}/{path}"),
    };
    let row = |format, options, outcome, origin| Row {
        id,
        name,
        format,
        options,
        outcome,
        covered_by: None,
        origin,
    };
    let bytes = match set.read(path) {
        Ok(bytes) => bytes,
        Err(_) if !set.is_exact => return None,
        Err(error) => {
            let outcome = Err(Unreadable::new(explain(&error)));
            return Some((row(None, Map::new(), outcome, None), BTreeSet::new()));
        }
    };
    let source = Source {
        name: file,
        bytes: &bytes,
    };
    let (format, options) = match chosen {
        Some((format, options)) => (Some(format), options),
        None if !set.is_exact && is_binary(&bytes) => (None, Map::new()),
        None => (
            formats().find(|format| format.recognizes(&source)),
            Map::new(),
        ),
    };
    let Some(format) = format else {
        let outcome = Err(diagnose::unknown(&bytes));
        let unknown = set.is_exact;
        return unknown.then(|| {
            (
                row(None, options, outcome, Some(origin.clone())),
                BTreeSet::new(),
            )
        });
    };
    let near = Near::new(set, path, environment_variables);
    let mut outcome = format.read(&source, &Chosen::new(format.options(), &options), &near);
    if let Ok(bundle) = &mut outcome
        && format.id() == DOTENV
        && file == ".env"
    {
        name_after_folder(bundle, &set.folder_of(path));
    }
    if let Ok(bundle) = &mut outcome {
        name_unnamed(bundle, file);
    }
    let used = near.used();
    Some((row(Some(format), options, outcome, Some(origin)), used))
}

/// Dự án nào cũng có file tên `.env`, nên lấy tên thư mục để phân biệt.
fn name_after_folder(bundle: &mut Bundle, folder: &str) {
    if let Some(environment) = bundle
        .environments
        .first_mut()
        .filter(|_| !folder.is_empty())
    {
        environment.name = folder.to_owned();
    }
}

/// Collection và môi trường không tên thì hiện ra thành một dòng trống, không biết là gì.
fn name_unnamed(bundle: &mut Bundle, file: &str) {
    let stem = file.split('.').find(|part| !part.is_empty());
    let name = stem.unwrap_or("Chưa đặt tên");
    for tree in &mut bundle.collections {
        if tree.doc.name().trim().is_empty() {
            doc_mut(tree).set_name(name.to_owned());
        }
    }
    let unnamed = |one: &&mut EnvironmentDoc| one.name.trim().is_empty();
    for environment in bundle.environments.iter_mut().filter(unnamed) {
        name.clone_into(&mut environment.name);
    }
}

/// Đủ để bỏ qua ảnh và file chương trình trong thư mục mà không phải thử từng định dạng.
fn is_binary(bytes: &[u8]) -> bool {
    let is_utf16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
    !is_utf16 && bytes[..bytes.len().min(1024)].contains(&0)
}
