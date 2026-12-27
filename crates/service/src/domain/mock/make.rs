//! Dựng mock từ collection, tài liệu mô tả API, JSON dán vào, mẫu có sẵn hoặc lịch sử gửi.

mod recorded;
mod templates;

pub(super) use recorded::{example, example_from};
use s1post_mock::Plan;
use s1post_store::{
    CollectionDoc, Doc, ExampleDoc, ExampleResponse, Field, MOCK_PORT, MockDoc, MockMode,
    MockSourceKind, Place, RequestDoc, StoreError, Tree, VariableDoc, Workspace, new_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use templates::MockTemplate;
use ts_rs::TS;

use super::{
    code::{self, Wanted},
    live::url,
};
use crate::{ApiError, ctx::Ctx};

/// Biến địa chỉ trong các collection do mock dựng ra.
const BASE: &str = "baseUrl";

#[derive(Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum MakeFrom {
    Collection {
        id: String,
    },
    /// File, chữ dán vào hoặc link tới tài liệu mô tả API.
    Spec {
        #[ts(type = "ImportSource")]
        source: Value,
    },
    /// Một địa chỉ với JSON trả về.
    Json {
        method: String,
        path: String,
        status: u16,
        body: String,
    },
    Template {
        template: MockTemplate,
    },
    /// Các lần gửi trong lịch sử.
    Sends {
        #[ts(type = "number[]")]
        ids: Vec<i64>,
    },
    /// File CSV hoặc JSON trên máy, mỗi file thành một loại dữ liệu.
    Rows {
        paths: Vec<String>,
    },
    /// Code trống để tự viết.
    Blank,
    /// Giỏ hàng mẫu.
    Cart,
    /// Thư mục `postman/mocks`, hoặc thư mục của một mock trong đó.
    Postman {
        path: String,
    },
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct MakeMock {
    from: MakeFrom,
    /// Môi trường cung cấp biến cho mẫu trả lời.
    environment: Option<String>,
    /// Trả lời bằng code. Chỉ dùng cho collection và tài liệu API; bỏ trống là trả lời bằng ví dụ.
    code: Option<MockMode>,
    /// Code tự sinh lại khi nguồn đổi mà chưa ai sửa tay.
    sync: Option<bool>,
}

#[derive(Serialize, TS)]
pub(super) struct MadeMock {
    mock: String,
    /// Collection mà mock dùng, khi có.
    collection: Option<String>,
    /// `true` khi collection vừa được tạo cùng mock.
    created: bool,
    /// Những gì không chuyển được.
    warnings: Vec<String>,
}

impl MadeMock {
    fn code(mock: String, collection: Option<String>) -> Self {
        Self {
            mock,
            collection,
            created: false,
            warnings: vec![],
        }
    }
}

pub(super) fn refused(message: impl Into<String>) -> StoreError {
    StoreError::Refused(message.into())
}

/// Cổng đầu tiên chưa mock nào trong workspace dùng.
pub(super) fn free_port(files: &Workspace) -> u16 {
    let used: Vec<u16> = files
        .mocks()
        .iter()
        .filter_map(|id| Plan::doc(files, id).ok())
        .map(|doc| doc.port)
        .collect();
    (MOCK_PORT..u16::MAX)
        .find(|port| !used.contains(port))
        .unwrap_or(MOCK_PORT)
}

/// Bản sao của một mock lấy cổng riêng và thôi trỏ vào môi trường của bản gốc, kẻo chạy nó lại đổi
/// địa chỉ mà bản gốc đang dùng.
pub(crate) fn detach_copy(files: &mut Workspace, id: &str) -> Result<(), StoreError> {
    let port = free_port(files);
    let mut doc = files.get(id)?.doc.as_ref().clone();
    if let Doc::Mock(mock) = &mut doc {
        mock.port = port;
        mock.address = None;
        files.save(id, doc, None)?;
    }
    Ok(())
}

/// Tên chưa mock nào dùng.
pub(super) fn free_name(files: &Workspace, name: &str) -> String {
    let taken = |name: &str| {
        let mocks = files.mocks().iter().filter_map(|id| files.get(id).ok());
        mocks.into_iter().any(|entry| entry.doc.name() == name)
    };
    if !taken(name) {
        return name.to_owned();
    }
    (2..)
        .map(|number| format!("{name} {number}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| name.to_owned())
}

pub(super) async fn make(ctx: Ctx, params: MakeMock) -> Result<MadeMock, ApiError> {
    let mut environment = params.environment;
    let wanted = params.code.map(|mode| Wanted {
        mode,
        sync: params.sync.unwrap_or(true),
    });
    let (collection, created) = match params.from {
        MakeFrom::Collection { id } => match wanted {
            Some(wanted) => {
                let kind = MockSourceKind::Collection;
                let mock = code::make_from(&ctx, kind, id.clone(), wanted, environment).await?;
                return Ok(MadeMock::code(mock, Some(id)));
            }
            None => (id, false),
        },
        MakeFrom::Spec { source } => match wanted {
            Some(wanted) => {
                let mock = code::make_from_spec(&ctx, source, wanted, environment).await?;
                return Ok(MadeMock::code(mock, None));
            }
            None => (import(&ctx, source).await?, true),
        },
        MakeFrom::Rows { paths } => {
            let wanted = Wanted {
                mode: MockMode::Stateful,
                sync: params.sync.unwrap_or(true),
            };
            let kind = MockSourceKind::Rows;
            let mock = code::make_from(&ctx, kind, paths.join("\n"), wanted, environment).await?;
            return Ok(MadeMock::code(mock, None));
        }
        MakeFrom::Cart => {
            let wanted = Wanted {
                mode: MockMode::Stateful,
                sync: false,
            };
            let kind = MockSourceKind::Sample;
            let mock = code::make_from(&ctx, kind, String::new(), wanted, environment).await?;
            return Ok(MadeMock::code(mock, None));
        }
        MakeFrom::Blank => {
            let mock = code::make_blank(&ctx, environment).await?;
            return Ok(MadeMock::code(mock, None));
        }
        MakeFrom::Postman { path } => {
            let (added, warnings) = code::import_postman(&ctx, path).await?;
            let mock = added.into_iter().next().unwrap_or_default();
            return Ok(MadeMock {
                warnings,
                ..MadeMock::code(mock, None)
            });
        }
        MakeFrom::Json {
            method,
            path,
            status,
            body,
        } => (from_json(&ctx, &method, &path, status, body).await?, true),
        MakeFrom::Template { template } => (from_template(&ctx, template).await?, true),
        MakeFrom::Sends { ids } => {
            let (collection, sent_with) = recorded::from_sends(&ctx, ids).await?;
            environment = environment.or(sent_with);
            (collection, true)
        }
    };
    let used = collection.clone();
    let mock = ctx
        .files(move |files| {
            let found = files.get(&used)?;
            if !matches!(found.doc.as_ref(), Doc::Collection(_)) {
                return Err(refused("mock chỉ dựng được từ một collection"));
            }
            let doc = MockDoc {
                name: free_name(files, found.doc.name()),
                collection: Some(used.clone()),
                environment: environment.filter(|id| files.get(id).is_ok()),
                port: free_port(files),
                ..MockDoc::default()
            };
            let mock = files.add(Doc::Mock(Box::new(doc)), &Place::default())?;
            if created {
                point_base(files, &used, &mock)?;
            }
            Ok(mock)
        })
        .await?;
    Ok(MadeMock {
        mock,
        collection: Some(collection),
        created,
        warnings: vec![],
    })
}

/// Collection vừa dựng chưa có địa chỉ thật, nên biến địa chỉ trỏ thẳng vào mock.
fn point_base(files: &mut Workspace, collection: &str, mock: &str) -> Result<(), StoreError> {
    let port = Plan::doc(files, mock).map_or(MOCK_PORT, |doc| doc.port);
    let entry = files.get(collection)?;
    let mut doc = entry.doc.as_ref().clone();
    let Doc::Collection(own) = &mut doc else {
        return Ok(());
    };
    let value = json!(url(port));
    match own.variables.iter_mut().find(|one| one.name == BASE) {
        // Tài liệu đã ghi địa chỉ server thật thì để nguyên.
        Some(old) if old.value.as_ref().is_some_and(|value| value != "") => return Ok(()),
        Some(old) => old.value = Some(value),
        None => own.variables.push(VariableDoc::new(BASE, value)),
    }
    files.save(collection, doc, None)?;
    Ok(())
}

async fn import(ctx: &Ctx, source: Value) -> Result<String, ApiError> {
    let workspace = ctx.space()?.id.clone();
    let call = |method: &'static str, params: Value| {
        let (app, workspace) = (ctx.app.clone(), workspace.clone());
        async move { app.call(Some(&workspace), method, params).await }
    };
    let id = new_id();
    let plan = call("import.read", json!({"id": id, "sources": [source]})).await?;
    let files = plan["files"].as_array().cloned().unwrap_or_default();
    let choices: Vec<Value> = files
        .iter()
        .filter(|file| file["error"].is_null())
        .map(|file| {
            let count = |key: &str| file[key].as_array().map_or(0, Vec::len);
            json!({
                "file": file["id"],
                "collections": vec!["add"; count("collections")],
                "environments": vec!["add"; count("environments")],
                "requests": true,
                "group": "API từ tài liệu",
            })
        })
        .collect();
    let done = call("import.apply", json!({"id": id, "choices": choices})).await;
    let collection = done.as_ref().ok().and_then(|done| {
        let items = done["items"].as_array()?;
        let found = items.iter().find(|item| item["kind"] == "collection")?;
        found["id"].as_str().map(str::to_owned)
    });
    if let Some(collection) = collection {
        return Ok(collection);
    }
    let _ = call("import.close", json!({"id": id})).await;
    let why = files
        .iter()
        .find_map(|file| file["error"]["message"].as_str());
    Err(ApiError::refused(why.map_or_else(
        || "không thấy API nào trong nội dung này để dựng mock".to_owned(),
        str::to_owned,
    )))
}

/// Một collection mới cùng các request của nó.
async fn add_collection(
    ctx: &Ctx,
    name: String,
    requests: Vec<RequestDoc>,
) -> Result<String, ApiError> {
    ctx.files(move |files| {
        let tree = Tree {
            id: new_id(),
            doc: Doc::Collection(CollectionDoc {
                name,
                ..CollectionDoc::default()
            })
            .into(),
            children: requests
                .into_iter()
                .map(|request| Tree::leaf(Doc::Request(Box::new(request))))
                .collect(),
        };
        files.insert(&tree, &Place::default())
    })
    .await
}

fn example_of(name: String, status: u16, body: String, kind: &str) -> ExampleDoc {
    let headers = match kind {
        "" => vec![],
        kind => vec![Field::new("Content-Type", kind)],
    };
    ExampleDoc {
        id: new_id(),
        name,
        response: ExampleResponse {
            status,
            headers,
            body,
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    }
}

/// Đường dẫn bắt đầu bằng `/`. Người dùng hay dán cả địa chỉ, nên bỏ phần đứng trước đường dẫn.
fn normal_path(path: &str) -> String {
    let path = path.trim();
    let path = if path.contains("://") || path.starts_with("{{") {
        recorded::path_of(path)
    } else {
        path
    };
    if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    }
}

async fn from_json(
    ctx: &Ctx,
    method: &str,
    path: &str,
    status: u16,
    body: String,
) -> Result<String, ApiError> {
    let method = method.trim().to_ascii_uppercase();
    let path = normal_path(path);
    if method.is_empty() || method.contains(' ') {
        return Err(ApiError::refused("hãy ghi method, ví dụ GET"));
    }
    if !(200..600).contains(&status) {
        return Err(ApiError::refused("status phải từ 200 tới 599"));
    }
    if let Err(error) = serde_json::from_str::<serde::de::IgnoredAny>(&body)
        && !body.contains("{{")
    {
        return Err(ApiError::refused(format!(
            "JSON sai ở dòng {}, cột {}",
            error.line(),
            error.column()
        )));
    }
    let request = RequestDoc {
        name: format!("{method} {path}"),
        method,
        url: format!("{{{{{BASE}}}}}{path}"),
        examples: vec![example_of(
            "Mẫu".into(),
            status,
            body,
            "application/json; charset=utf-8",
        )],
        ..RequestDoc::default()
    };
    add_collection(ctx, format!("API {path}"), vec![request]).await
}

async fn from_template(ctx: &Ctx, template: MockTemplate) -> Result<String, ApiError> {
    let requests = template
        .addresses()
        .into_iter()
        .map(|address| {
            let kind = if address.body.is_empty() {
                ""
            } else {
                "application/json; charset=utf-8"
            };
            let example = example_of("Thành công".into(), address.status, address.body, kind);
            RequestDoc {
                name: address.name,
                method: address.method.into(),
                url: format!("{{{{{BASE}}}}}{}", address.path),
                examples: vec![example],
                ..RequestDoc::default()
            }
        })
        .collect();
    add_collection(ctx, template.name().into(), requests).await
}
