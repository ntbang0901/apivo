//! Dataset làm nguồn của mock: mỗi nguồn file là một bảng.

use std::path::{Path, PathBuf};

use s1post_dataset::{Cache, Files, chosen, first_rows};
use s1post_store::{DatasetDoc, Doc, Workspace, dataset_file};

use super::{
    MayRead, Table, rows,
    source::{allowed, source_path},
};

/// Dataset đã tìm thấy.
#[derive(Clone, Debug)]
pub struct DatasetPick {
    pub name: String,
    /// Đường dẫn file của các nguồn tính từ đây.
    pub root: PathBuf,
    pub doc: DatasetDoc,
}

fn is_file_name(wanted: &str) -> bool {
    let end = Path::new(wanted).extension();
    end.is_some_and(|end| end.eq_ignore_ascii_case("yaml") || end.eq_ignore_ascii_case("yml"))
}

fn picked(root: &Path, doc: &DatasetDoc) -> DatasetPick {
    DatasetPick {
        name: doc.name.clone(),
        root: root.to_owned(),
        doc: doc.clone(),
    }
}

/// `wanted` là ID hay tên dataset của workspace, hoặc đường dẫn tới một file dataset. `None` là không
/// có dataset nào như vậy.
pub fn dataset_of(
    files: &Workspace,
    wanted: &str,
    may_read: MayRead<'_>,
) -> Result<Option<DatasetPick>, String> {
    let root = files.root();
    let entries = files.datasets().iter().filter_map(|id| files.get(id).ok());
    let path = source_path(root, wanted);
    let is_path = is_file_name(wanted) && path.is_file();
    let found = if is_path {
        allowed(root, &path, may_read)?;
        let real = path.canonicalize().ok();
        let listed = entries
            .into_iter()
            .find(|entry| entry.path.canonicalize().ok() == real);
        let Some(entry) = listed else {
            let doc = dataset_file(&path)
                .map_err(|error| format!("không đọc được dataset {wanted}: {error}"))?;
            // File đứng ngoài `datasets/` thì đường dẫn nguồn tính từ thư mục của nó.
            return Ok(Some(picked(path.parent().unwrap_or(root), &doc)));
        };
        entry
    } else {
        match chosen(entries, wanted, |entry| (&entry.id, entry.doc.name())) {
            Ok(entry) => entry,
            Err(same) if same.is_empty() => return Ok(None),
            Err(_) => return Err(format!("có nhiều dataset tên {wanted}, hãy dùng ID")),
        }
    };
    if let Some(problem) = &found.problem {
        return Err(format!(
            "file dataset {wanted} đang hỏng: {}",
            problem.message
        ));
    }
    match found.doc.as_ref() {
        Doc::Dataset(doc) => Ok(Some(picked(root, doc))),
        _ => Err(format!("{wanted} không phải dataset")),
    }
}

/// Những dòng đầu của từng nguồn. Đọc file lớn mất nhiều giây, nên đừng gọi khi đang khóa workspace.
pub fn dataset_tables(
    pick: &DatasetPick,
    cache: &Cache,
    outside: MayRead<'_>,
) -> Result<Vec<Table>, String> {
    if pick.doc.sources.is_empty() {
        return Err(format!("dataset «{}» chưa có nguồn nào", pick.name));
    }
    let files = Files {
        root: &pick.root,
        outside,
    };
    let tables = pick.doc.sources.iter().map(|source| {
        let rows = first_rows(cache, files, source, rows::SEEDS)
            .map_err(|trouble| format!("nguồn «{}»: {trouble}", source.name))?;
        Ok(Table {
            name: source.name.clone(),
            rows,
        })
    });
    tables.collect()
}

/// Câu lỗi khi nguồn ghi trong mock trỏ tới dataset đã mất. Chỗ đó thường là một ID, không đáng hiện.
pub const DATASET_GONE: &str = "dataset nguồn của mock không còn";
