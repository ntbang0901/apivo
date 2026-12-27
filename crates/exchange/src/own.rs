use std::{collections::BTreeMap, sync::Arc};

use s1post_core::APP_NAME;
use s1post_store::{
    CollectionDoc, Doc, FolderDoc, GLOBALS, ProxyChoice, Tree, VariableDoc, new_id,
};
use serde_json::{Map, Value};

use crate::{
    Beside, Bundle, Chosen, ENVIRONMENT_ID, Format, Source, Unreadable,
    yaml::{self, top_value},
};

const KINDS: [&str; 5] = [
    "collection",
    "folder",
    "request",
    "environment",
    "websocket",
];
const GROUP_FILES: [&str; 2] = ["collection.yaml", "folder.yaml"];
/// Phần tử không ghi thứ tự đứng cuối, như khi mở workspace.
const LAST: i64 = i64::MAX;

/// File của chính app, ví dụ một collection chép từ workspace khác.
pub struct Own;

impl Format for Own {
    fn id(&self) -> &'static str {
        "s1post"
    }

    fn name(&self) -> &'static str {
        APP_NAME
    }

    fn recognizes(&self, source: &Source) -> bool {
        let head = source.head();
        let is_ours = top_value(&head, "kind").is_some_and(|kind| KINDS.contains(&kind));
        is_ours && top_value(&head, "id").is_some()
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let mut bundle = Bundle::default();
        let file = File::parse(source.bytes)?;
        bundle.order = Some(file.order);
        match file.doc {
            Doc::Dataset(_) => {
                return Err(Unreadable::new(
                    "dataset không nhập được ở đây, hãy chép file vào thư mục datasets của workspace",
                ));
            }
            Doc::Request(doc) => bundle.requests.push(*doc),
            Doc::WebSocket(_) | Doc::Grpc(_) => bundle.others.push(file.doc),
            Doc::Environment(mut doc) => {
                for variable in doc.variables.iter().filter(|one| lacks_value(one)) {
                    bundle.note(variable.name.clone(), NO_VALUE);
                }
                if file.id == GLOBALS {
                    bundle.globals = doc.variables;
                } else {
                    doc.extra.insert(ENVIRONMENT_ID.into(), file.id.into());
                    bundle.environments.push(doc);
                }
            }
            // Mock chỉ có nghĩa trong workspace của nó, nên không nhận diện ở `KINDS`.
            Doc::Mock(_) => {}
            Doc::Collection(_) | Doc::Folder(_) => {
                let children = children(&beside.list(), beside, &mut bundle);
                let doc = match file.doc {
                    Doc::Folder(folder) => Doc::Collection(outermost(folder)),
                    doc => doc,
                };
                if let Doc::Collection(doc) = &doc {
                    for variable in doc.variables.iter().filter(|one| lacks_value(one)) {
                        bundle.note(variable.name.clone(), NO_VALUE);
                    }
                }
                let tree = Tree {
                    id: file.id,
                    doc: Arc::new(doc),
                    children,
                };
                tree.visit(&mut |one| {
                    if let Some((name, host)) = own_proxy(&one.doc) {
                        bundle.note(name, proxy_note(host));
                    }
                });
                bundle.collections.push(tree);
            }
        }
        Ok(bundle)
    }
}

/// File xuất kèm bí mật thì có sẵn giá trị.
fn lacks_value(variable: &VariableDoc) -> bool {
    variable.secret && variable.value.is_none()
}

/// Tên và máy proxy của collection hay folder có proxy riêng.
fn own_proxy(doc: &Doc) -> Option<(&str, &str)> {
    let (name, settings) = match doc {
        Doc::Collection(doc) => (&doc.name, &doc.settings),
        Doc::Folder(doc) => (&doc.name, &doc.settings),
        Doc::Request(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Environment(_)
        | Doc::Dataset(_)
        | Doc::Mock(_) => return None,
    };
    let Some(ProxyChoice::Custom { url, .. }) = &settings.proxy else {
        return None;
    };
    // Bỏ tên và mật khẩu gõ liền trong địa chỉ.
    let host = url.rsplit('@').next().unwrap_or_default();
    Some((name, host))
}

/// File có thể của người khác, mà ai giữ proxy thì thấy được mọi request đi qua nó.
fn proxy_note(host: &str) -> String {
    format!(
        "request bên trong đi qua proxy riêng {host}. Không tin máy đó thì đổi ở tab Cài đặt trước \
         khi gửi"
    )
}

const NO_VALUE: &str =
    "biến bí mật không có giá trị trong file. Hãy nhập giá trị sau khi thêm vào đây";

struct File {
    id: String,
    order: i64,
    doc: Doc,
}

impl File {
    fn parse(bytes: &[u8]) -> Result<Self, Unreadable> {
        let mut map: Map<String, Value> = yaml::parse(bytes)?;
        let id = map
            .shift_remove("id")
            .and_then(|id| id.as_str().map(str::to_owned));
        let order = map.shift_remove("order").and_then(|order| order.as_i64());
        let doc = serde_json::from_value(map.into()).map_err(|_| {
            Unreadable::new(format!("file có mục không đúng kiểu mà {APP_NAME} dùng"))
        })?;
        Ok(Self {
            id: id.filter(|id| !id.trim().is_empty()).unwrap_or_else(new_id),
            order: order.unwrap_or(LAST),
            doc,
        })
    }
}

/// `paths` là mọi file nằm trong thư mục của collection hay folder đang đọc.
fn children(paths: &[String], beside: &dyn Beside, bundle: &mut Bundle) -> Vec<Tree> {
    let mut found: Vec<(i64, String, Tree)> = vec![];
    let mut folders: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let visible = |path: &&String| {
        path.ends_with(".yaml") && !path.split('/').any(|part| part.starts_with('.'))
    };
    for path in paths.iter().filter(visible) {
        if let Some((folder, _)) = path.split_once('/') {
            folders.entry(folder).or_default().push(path.clone());
        } else if !GROUP_FILES.contains(&path.as_str())
            && let Some(file) = open(path, beside, bundle)
        {
            if file.doc.kind().is_item() {
                found.push((file.order, path.clone(), tree(file, vec![])));
            } else {
                bundle.note(path.clone(), "file này không phải request nên bị bỏ qua");
            }
        }
    }
    for (name, paths) in folders {
        let inside = Within { name, beside };
        let paths: Vec<String> = paths
            .iter()
            .filter_map(|path| Some(path.strip_prefix(name)?.strip_prefix('/')?.to_owned()))
            .collect();
        // Thư mục không có file mô tả vẫn là một folder, mang tên của thư mục.
        let described = paths.iter().any(|path| path == GROUP_FILES[1]);
        let file = described
            .then(|| open(GROUP_FILES[1], &inside, bundle))
            .flatten();
        let file = file.unwrap_or_else(|| File {
            id: new_id(),
            order: LAST,
            doc: Doc::Folder(FolderDoc {
                name: name.to_owned(),
                ..FolderDoc::default()
            }),
        });
        let children = children(&paths, &inside, bundle);
        found.push((file.order, name.to_owned(), tree(file, children)));
    }
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    found.into_iter().map(|(_, _, tree)| tree).collect()
}

fn open(path: &str, beside: &dyn Beside, bundle: &mut Bundle) -> Option<File> {
    let file = beside
        .read(path)
        .map_err(|error| Unreadable::new(error.to_string()))
        .and_then(|bytes| File::parse(&bytes));
    match file {
        Ok(file) => Some(file),
        Err(error) => {
            let line = error
                .at
                .map(|(line, _)| format!(" (dòng {line})"))
                .unwrap_or_default();
            bundle.note(path, format!("bị bỏ qua: {error}{line}"));
            None
        }
    }
}

fn tree(file: File, children: Vec<Tree>) -> Tree {
    Tree {
        id: file.id,
        doc: Arc::new(file.doc),
        children,
    }
}

fn outermost(folder: FolderDoc) -> CollectionDoc {
    // Kể đủ từng trường, để folder có thêm trường mới thì không ai quên chép nó sang.
    let FolderDoc {
        name,
        description,
        tags,
        headers,
        auth,
        scripts,
        checks,
        settings,
        grpc,
        extra,
    } = folder;
    CollectionDoc {
        name,
        description,
        tags,
        headers,
        auth,
        scripts,
        checks,
        settings,
        grpc,
        extra,
        ..CollectionDoc::default()
    }
}

/// File đi kèm nhìn từ một thư mục con.
struct Within<'a> {
    name: &'a str,
    beside: &'a dyn Beside,
}

impl Beside for Within<'_> {
    fn read(&self, reference: &str) -> std::io::Result<Vec<u8>> {
        self.beside.read(&format!("{}/{reference}", self.name))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use s1post_store::{EnvironmentDoc, Place, RequestDoc, Workspace};

    use super::*;
    use crate::testing::read_beside;

    struct OnDisk(std::path::PathBuf);

    impl Beside for OnDisk {
        fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
            std::fs::read(self.0.join(reference))
        }

        fn list(&self) -> Vec<String> {
            let mut found = vec![];
            let mut dirs = vec![self.0.clone()];
            while let Some(dir) = dirs.pop() {
                for entry in std::fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        dirs.push(path);
                    } else {
                        let path = path.strip_prefix(&self.0).unwrap();
                        found.push(path.to_str().unwrap().to_owned());
                    }
                }
            }
            found.sort();
            found
        }
    }

    fn request(name: &str) -> Tree {
        let doc = RequestDoc {
            name: name.into(),
            url: "https://a.vn/{{x}}".into(),
            ..RequestDoc::default()
        };
        Tree::leaf(Doc::Request(Box::new(doc)))
    }

    #[test]
    fn a_collection_copied_from_a_workspace_reads_back_the_same() {
        let home = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::create(home.path(), "Gốc").unwrap();
        let folder = Tree {
            children: vec![request("Tìm 😀"), request("Collection")],
            ..Tree::leaf(Doc::Folder(FolderDoc {
                name: "Sách".into(),
                ..FolderDoc::default()
            }))
        };
        let tree = Tree {
            children: vec![request("Z đứng đầu"), folder, request("A đứng cuối")],
            ..Tree::leaf(Doc::Collection(CollectionDoc {
                name: "Cửa hàng".into(),
                ..CollectionDoc::default()
            }))
        };
        let id = workspace.insert(&tree, &Place::default()).unwrap();
        let entry = workspace.get(&id).unwrap();
        let dir = OnDisk(entry.path.parent().unwrap().to_owned());
        let bytes = std::fs::read(&entry.path).unwrap();
        let bundle = read_beside("collection.yaml", &bytes, &dir).unwrap();
        assert_eq!(bundle.collections, [workspace.tree(&id).unwrap()]);
        assert_eq!(bundle.notes, []);

        std::fs::write(dir.0.join("hong.yaml"), "kind: request\nurl: {{x}}/a\n").unwrap();
        let bundle = read_beside("collection.yaml", &bytes, &dir).unwrap();
        assert_eq!(bundle.notes[0].place, "hong.yaml");
        assert_eq!(bundle.collections[0].children.len(), 3);
    }

    #[test]
    fn a_folder_opened_on_its_own_keeps_all_it_shares_with_the_requests_inside() {
        let file = "kind: folder\nid: f1\nname: Đơn\ndescription: ghi chú\ntags: [a]\n\
            headers:\n- name: X-A\n  value: '1'\nauth:\n  type: bearer\n  token: '{{t}}'\n\
            scripts:\n  beforeRequest: a()\nchecks:\n- check: status\n  is: equals\n  value: '200'\n\
            settings:\n  timeoutMs: 5\nx-cua-toi: 1\n";
        let bundle = read_beside("folder.yaml", file.as_bytes(), &crate::Alone).unwrap();
        let read = serde_json::to_value(bundle.collections[0].doc.as_ref()).unwrap();
        let folder = File::parse(file.as_bytes()).unwrap().doc;
        let folder = serde_json::to_value(folder).unwrap();
        for (key, value) in folder.as_object().unwrap() {
            if key != "kind" {
                assert_eq!(read[key], *value, "{key}");
            }
        }
    }

    #[test]
    fn a_proxy_that_comes_with_the_file_is_pointed_out_without_its_password() {
        let file = "kind: collection\nid: c1\nname: Bán lẻ\nsettings:\n  proxy:\n    mode: custom\n    \
            url: http://an:mat-khau@la.test:8080\n";
        let bundle = read_beside("collection.yaml", file.as_bytes(), &crate::Alone).unwrap();
        let [note] = &bundle.notes[..] else {
            panic!("{:?}", bundle.notes);
        };
        assert_eq!(note.place, "Bán lẻ");
        assert!(note.text.contains("proxy riêng la.test:8080"));
        assert!(!note.text.contains("mat-khau"));
    }

    #[test]
    fn environments_keep_their_old_id_and_say_which_values_are_missing() {
        let home = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::create(home.path(), "Gốc").unwrap();
        let secret = VariableDoc {
            secret: true,
            ..VariableDoc::new("mật khẩu", "s3")
        };
        let doc = EnvironmentDoc {
            name: "Thử".into(),
            variables: vec![secret],
            ..EnvironmentDoc::default()
        };
        let id = workspace
            .add(Doc::Environment(doc), &Place::default())
            .unwrap();
        let bytes = std::fs::read(&workspace.get(&id).unwrap().path).unwrap();
        let bundle = read_beside("thu.yaml", &bytes, &crate::Alone).unwrap();
        assert_eq!(bundle.environments[0].extra[ENVIRONMENT_ID], id);
        assert_eq!(bundle.notes[0].place, "mật khẩu");
    }
}
