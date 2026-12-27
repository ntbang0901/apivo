//! Những chỗ nhắc tới phần tử, file hay mục trong két mà có thể không còn.

use std::{collections::HashMap, path::Path};

use super::{Finding, FindingCode, Item, finding, line_of};
use crate::{BodyDoc, BodyKind, Doc, Kind, PartKind};

struct Known<'a> {
    ids: &'a HashMap<String, Kind>,
    /// Tên mọi request, cho `$response('Tên')`.
    requests: Vec<&'a str>,
    /// ID ví dụ của từng request. Request theo một request gốc thì không có ở đây, vì ví dụ có thể
    /// nằm ở request gốc.
    examples: HashMap<&'a str, Vec<&'a str>>,
}

impl Known<'_> {
    fn is(&self, id: &str, kind: Kind) -> bool {
        self.ids.get(id) == Some(&kind)
    }

    fn exists(&self, id: &str) -> bool {
        self.ids.contains_key(id)
    }
}

pub(super) fn check(
    root: &Path,
    items: &[Item],
    ids: &HashMap<String, Kind>,
    vault: Option<&[String]>,
    findings: &mut Vec<Finding>,
) {
    let known = Known {
        ids,
        requests: items
            .iter()
            .filter(|item| item.kind == Kind::Request)
            .map(|item| item.parsed.doc.name())
            .collect(),
        examples: items.iter().filter_map(own_examples).collect(),
    };
    for item in items {
        let mut lost = vec![];
        pointers(&item.parsed.doc, &known, &mut lost);
        files(root, &item.parsed.doc, &mut lost);
        definition(root, &item.parsed.doc, &mut lost);
        examples(&item.parsed.doc, &mut lost);
        let text = &item.text;
        for wanted in calls(text, "$response(") {
            let found = match wanted.rsplit_once(" #") {
                Some((_, id)) => known.ids.keys().any(|known| known.starts_with(id)),
                None => known.requests.contains(&wanted.as_str()),
            };
            if !found && !wanted.contains("{{") {
                lost.push(Lost {
                    message: format!(
                        "lấy response của request \"{wanted}\" không còn trong workspace"
                    ),
                    before: "$response(",
                    name: wanted,
                });
            }
        }
        if let Some(vault) = vault {
            for name in vault_names(text) {
                if !vault.contains(&name) {
                    lost.push(Lost {
                        message: format!("trỏ tới mục \"{name}\" không có trong két của máy này"),
                        before: "{{vault:",
                        name,
                    });
                }
            }
        }
        lost.sort();
        lost.dedup();
        for one in lost {
            findings.push(Finding {
                line: line_of(text, |line| {
                    line.contains(one.before) && line.contains(&one.name)
                }),
                ..finding(&item.path, FindingCode::MissingReference, one.message)
            });
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Lost {
    message: String,
    /// Chữ đứng trước chỗ nhắc tới, vì cái tên đứng một mình có thể nằm ở dòng khác, như chính tên
    /// của file này.
    before: &'static str,
    name: String,
}

fn pointers(doc: &Doc, known: &Known, lost: &mut Vec<Lost>) {
    let mut gone = |message: &str, id: &str| {
        lost.push(Lost {
            message: message.to_owned(),
            before: "",
            name: id.to_owned(),
        });
    };
    let auth = match doc {
        Doc::Request(doc) => {
            if let Some(link) = &doc.link
                && !known.is(&link.to, Kind::Request)
            {
                gone("request gốc mà request này theo không còn", &link.to);
            }
            &doc.auth
        }
        Doc::Environment(doc) => {
            if let Some(from) = &doc.extends
                && !known.is(from, Kind::Environment)
            {
                gone("môi trường được kế thừa không còn", from);
            }
            return;
        }
        Doc::Collection(doc) => {
            for id in &doc.environments {
                if !known.is(id, Kind::Environment) {
                    gone("môi trường đi kèm collection không còn", id);
                }
            }
            for run in &doc.runs {
                for id in run.clone().targets() {
                    if !known.exists(id) {
                        gone("cách chạy đã lưu trỏ tới phần tử không còn", id);
                    }
                }
            }
            &doc.auth
        }
        Doc::Folder(doc) => &doc.auth,
        Doc::Dataset(doc) => {
            for view in &doc.views {
                if let Some(id) = &view.source
                    && !doc.sources.iter().any(|source| source.id == *id)
                {
                    gone("nguồn mà view hỏi thẳng không còn", id);
                }
            }
            return;
        }
        Doc::WebSocket(doc) => &doc.auth,
        Doc::Grpc(doc) => &doc.auth,
        Doc::Mock(doc) => {
            if let Some(id) = &doc.collection
                && !known.is(id, Kind::Collection)
            {
                gone("collection của mock không còn", id);
            }
            if let Some(id) = &doc.environment
                && !known.is(id, Kind::Environment)
            {
                gone("môi trường của mock không còn", id);
            }
            if let Some(at) = &doc.address
                && !known.is(&at.environment, Kind::Environment)
            {
                gone("môi trường được trỏ vào mock không còn", &at.environment);
            }
            for (request, example) in doc.scenarios.iter().flat_map(|one| &one.pins) {
                if !known.is(request, Kind::Request) {
                    gone("kịch bản ghim ví dụ của một request không còn", request);
                } else if let Some(examples) = known.examples.get(request.as_str())
                    && !examples.contains(&example.as_str())
                {
                    gone("ví dụ được ghim trong kịch bản không còn", example);
                }
            }
            return;
        }
    };
    if let Some(auth) = auth.as_ref().filter(|auth| auth.kind == "loginRequest")
        && let Some(id) = auth.params.get("request").and_then(|id| id.as_str())
        && !id.is_empty()
        && !known.is(id, Kind::Request)
    {
        gone("request đăng nhập dùng để lấy token không còn", id);
    }
}

fn own_examples(item: &Item) -> Option<(&str, Vec<&str>)> {
    let Doc::Request(doc) = &item.parsed.doc else {
        return None;
    };
    let ids = doc.examples.iter().map(|one| one.id.as_str()).collect();
    let id = item.parsed.id.as_deref()?;
    doc.link.is_none().then_some((id, ids))
}

fn body_files(body: &BodyDoc) -> Vec<&str> {
    match body.kind {
        BodyKind::File => vec![&body.file],
        BodyKind::Multipart => body
            .parts
            .iter()
            .filter(|part| part.kind == PartKind::File && part.enabled && part.content.is_empty())
            .flat_map(|part| part.files.iter().map(String::as_str))
            .collect(),
        _ => vec![],
    }
}

fn definition(root: &Path, doc: &Doc, lost: &mut Vec<Lost>) {
    let found = match doc {
        Doc::Grpc(doc) => &doc.definition,
        Doc::Collection(doc) => &doc.grpc.definition,
        Doc::Folder(doc) => &doc.grpc.definition,
        _ => return,
    };
    // Đang hỏi thẳng server thì danh sách file không được dùng tới.
    let Some(used) = found.as_ref().filter(|found| !found.reflection) else {
        return;
    };
    let files = used.files.iter().map(|path| ("file định nghĩa gRPC", path));
    let folders = used.import_paths.iter();
    let folders = folders.map(|path| ("thư mục import gRPC", path));
    for (what, path) in files.chain(folders) {
        let is_elsewhere = path.contains("://") || path.contains("{{");
        // `files` nhận cả thư mục nên chỉ hỏi có hay không.
        if !path.is_empty() && !is_elsewhere && !root.join(path).exists() {
            lost.push(Lost {
                message: format!("{what} \"{path}\" không còn"),
                before: "",
                name: path.clone(),
            });
        }
    }
}

fn files(root: &Path, doc: &Doc, lost: &mut Vec<Lost>) {
    let (what, files) = match doc {
        Doc::Request(doc) => ("file đính kèm", body_files(&doc.body)),
        Doc::Dataset(doc) => (
            "file dữ liệu",
            doc.sources.iter().map(|one| one.path.as_str()).collect(),
        ),
        _ => return,
    };
    for file in files {
        // Đường dẫn có biến thì tới lúc gửi mới biết.
        if !file.is_empty() && !file.contains("{{") && !root.join(file).is_file() {
            lost.push(Lost {
                message: format!("{what} \"{file}\" không còn"),
                before: "",
                name: file.to_owned(),
            });
        }
    }
}

/// Dòng kiểm tra so với một ví dụ đã đổi tên hay đã xóa thì lần chạy nào cũng hỏng.
fn examples(doc: &Doc, lost: &mut Vec<Lost>) {
    let Doc::Request(doc) = doc else { return };
    // Ví dụ có thể nằm ở request gốc.
    if doc.link.is_some() {
        return;
    }
    let wanted = doc.checks.iter().filter(|row| row.check == "example");
    for name in wanted.map(|row| &row.path).filter(|name| !name.is_empty()) {
        if !doc.examples.iter().any(|example| example.name == *name) {
            lost.push(Lost {
                message: format!(
                    "dòng kiểm tra so với ví dụ \"{name}\" không còn trong request này"
                ),
                before: "path:",
                name: name.clone(),
            });
        }
    }
}

/// Chuỗi đầu tiên đưa vào mỗi lời gọi `name(`, ví dụ tên request trong `$response('Tên', …)`.
fn calls(text: &str, name: &str) -> Vec<String> {
    text.split(name)
        .skip(1)
        .filter_map(|rest| {
            let rest = rest.trim_start();
            // Trong YAML, dấu nháy đơn nằm giữa hai dấu nháy đơn được viết đôi.
            let (quote, rest) = ["''", "'", "\\\"", "\""]
                .iter()
                .find_map(|quote| Some((*quote, rest.strip_prefix(quote)?)))?;
            Some(rest.split_once(quote)?.0.to_owned())
        })
        .collect()
}

fn vault_names(text: &str) -> Vec<String> {
    text.split("{{vault:")
        .skip(1)
        .filter_map(|rest| Some(rest.split_once("}}")?.0.trim().to_owned()))
        .filter(|name| !name.is_empty() && !name.contains('{'))
        .collect()
}
