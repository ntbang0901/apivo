//! Mẫu đi kèm app để bắt đầu nhanh. Mỗi mẫu là một thư mục trong `templates/`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use s1post_store::{Manifest, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ENVIRONMENT;

macro_rules! files {
    ($dir:literal: $($file:literal),* $(,)?) => {
        &[$((
            $file,
            include_str!(concat!("../../../templates/", $dir, "/", $file)),
        )),*]
    };
}

const PROJECT: &[(&str, &str)] = files!(
    "project":
    "collections/api/collection.yaml",
    "collections/api/health-check.yaml",
    "collections/api/items/create.yaml",
    "collections/api/items/delete.yaml",
    "collections/api/items/folder.yaml",
    "collections/api/items/get-one.yaml",
    "collections/api/items/list.yaml",
    "collections/api/items/update.yaml",
    "collections/api/sign-in.yaml",
    "environments/dev.yaml",
    "environments/production.yaml",
    "environments/staging.yaml",
);
const TESTING: &[(&str, &str)] = files!(
    "testing":
    "collections/post-tests/collection.yaml",
    "collections/post-tests/create-post.yaml",
    "collections/post-tests/get-post.yaml",
    "collections/post-tests/missing-post.yaml",
    "data/posts.csv",
    "environments/test-server.yaml",
);
const PLAYGROUND: &[(&str, &str)] = files!(
    "playground":
    "collections/playground/1-first-request.yaml",
    "collections/playground/2-add-params.yaml",
    "collections/playground/3-send-data.yaml",
    "collections/playground/4-use-variables.yaml",
    "collections/playground/5-keep-a-value.yaml",
    "collections/playground/6-use-the-value.yaml",
    "collections/playground/7-automated-tests.yaml",
    "collections/playground/collection.yaml",
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Template {
    /// Ba môi trường và một bộ request mẫu cho server của người dùng.
    Project,
    /// Collection có kiểm tra và file dữ liệu CSV.
    Testing,
    /// Bài học nhỏ, gọi tới vài server công khai.
    Playground,
}

impl Template {
    fn files(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Project => PROJECT,
            Self::Testing => TESTING,
            Self::Playground => PLAYGROUND,
        }
    }

    /// ID môi trường được chọn sẵn.
    fn environment(self) -> Option<&'static str> {
        match self {
            Self::Project => Some("dev"),
            Self::Testing => Some("test-server"),
            Self::Playground => None,
        }
    }

    pub fn create(self, root: &Path, name: &str) -> Result<Workspace, StoreError> {
        let files = self.files();
        let clash = files.iter().find(|(file, _)| root.join(file).exists());
        if let Some((file, _)) = clash {
            return Err(StoreError::Refused(format!(
                "this directory already has {file}. Choose another directory for this template"
            )));
        }
        let mut written = vec![];
        let result = self.fill(root, name, &mut written);
        if result.is_err() {
            for path in written {
                let _ = fs::remove_file(path);
            }
        }
        result
    }

    /// `s1post.yaml` được ghi sau cùng, nên hỏng giữa chừng thì chưa có workspace nào.
    fn fill(
        self,
        root: &Path,
        name: &str,
        written: &mut Vec<PathBuf>,
    ) -> Result<Workspace, StoreError> {
        if Workspace::is_workspace(root) {
            return Workspace::create(root, name);
        }
        for (file, text) in self.files() {
            let path = root.join(file);
            let failed = |source| StoreError::Io {
                path: path.clone(),
                source,
            };
            fs::create_dir_all(path.parent().unwrap_or(root)).map_err(failed)?;
            fs::write(&path, text).map_err(failed)?;
            written.push(path);
        }
        let mut workspace = Workspace::create(root, name)?;
        if let Some(id) = self.environment() {
            let mut manifest = Manifest::clone(workspace.manifest());
            manifest.extra.insert(ENVIRONMENT.into(), id.into());
            workspace.set_manifest(manifest)?;
        }
        Ok(workspace)
    }
}

#[cfg(test)]
mod tests {
    use s1post_store::Doc;

    use super::*;

    fn on_disk(dir: &Path, root: &Path, found: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                on_disk(&path, root, found);
            } else {
                let name = path.strip_prefix(root).unwrap();
                found.push(name.to_string_lossy().replace('\\', "/"));
            }
        }
    }

    #[test]
    fn every_template_file_is_bundled_and_readable() {
        for (template, dir) in [
            (Template::Project, "project"),
            (Template::Testing, "testing"),
            (Template::Playground, "playground"),
        ] {
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("templates")
                .join(dir);
            let mut found = vec![];
            on_disk(&root, &root, &mut found);
            found.sort();
            let bundled: Vec<_> = template.files().iter().map(|(file, _)| *file).collect();
            assert_eq!(found, bundled);

            let place = tempfile::tempdir().unwrap();
            let workspace = template.create(place.path(), "Test").unwrap();
            let environment = template.environment();
            assert!(environment.is_none_or(|id| workspace.get(id).is_ok()));
            let mut waiting: Vec<String> = workspace.collections().to_vec();
            waiting.extend(workspace.environments().iter().cloned());
            assert!(!waiting.is_empty());
            while let Some(id) = waiting.pop() {
                let entry = workspace.get(&id).unwrap();
                assert_eq!(entry.problem, None, "{}", entry.path.display());
                let unknown = match entry.doc.as_ref() {
                    Doc::Collection(doc) => &doc.extra,
                    Doc::Folder(doc) => &doc.extra,
                    Doc::Request(doc) => &doc.extra,
                    Doc::Environment(doc) => &doc.extra,
                    Doc::Dataset(doc) => &doc.extra,
                    Doc::WebSocket(doc) => &doc.extra,
                    Doc::Grpc(doc) => &doc.extra,
                    Doc::Mock(doc) => &doc.extra,
                };
                assert!(unknown.is_empty(), "{unknown:?}");
                waiting.extend(entry.children.iter().cloned());
            }
        }
    }

    #[test]
    fn a_template_never_overwrites_and_leaves_nothing_behind() {
        let place = tempfile::tempdir().unwrap();
        let mine = place.path().join("data/posts.csv");
        fs::create_dir_all(mine.parent().unwrap()).unwrap();
        fs::write(&mine, "của tôi").unwrap();
        let error = Template::Testing.create(place.path(), "Test").unwrap_err();
        assert!(error.to_string().contains("data/posts.csv"), "{error}");
        assert_eq!(fs::read_to_string(&mine).unwrap(), "của tôi");
        assert!(!Workspace::is_workspace(place.path()));
        assert!(!place.path().join("collections").exists());
    }
}
