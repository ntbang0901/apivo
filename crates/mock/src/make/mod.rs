//! Sinh code cho mock từ operation của một đặc tả hay collection, từ bảng dữ liệu, hoặc giỏ hàng mẫu.

mod add;
mod collection;
mod dataset;
mod guess;
mod js;
mod rows;
mod source;
mod stateful;

pub use add::{add_code_mock, add_postman, free_mock_name, free_mock_port, new_code_mock};
pub use collection::{collection_operations, tree_operations};
pub use dataset::{DATASET_GONE, DatasetPick, dataset_of, dataset_tables};
pub use rows::{Table, table};
use s1post_spec::ApiOperation;
use s1post_store::MockMode;
use serde_json::Value;
pub use source::{
    Fetched, Freshness, MayRead, apply, freshness, from_source, from_spec, is_link, source_path,
    stored_path, write,
};

const REST: &str = include_str!("rest.js");
const CART: &str = include_str!("cart.js");
/// Code trống để người dùng tự viết, có sẵn một địa chỉ.
pub const BLANK: &str = include_str!("blank.js");

#[derive(Clone, Copy, Debug)]
pub enum Origin<'a> {
    Operations(&'a [ApiOperation]),
    /// Mock từ bảng luôn có dữ liệu.
    Tables(&'a [Table]),
    Cart,
}

/// Code vừa sinh: kịch bản mặc định và file dùng chung `lib/rest.js`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// Tên gợi ý cho mock mới.
    pub name: String,
    pub main: String,
    pub rest: String,
}

impl Made {
    pub fn hash(&self) -> String {
        code_hash(&self.main, &self.rest)
    }
}

/// Dấu của code, để biết người dùng đã sửa sau khi sinh hay chưa. FNV-1a, vì dấu này nằm trong file và phải
/// giữ nguyên giữa các bản của app.
pub fn code_hash(main: &str, rest: &str) -> String {
    let bytes = main.bytes().chain([0]).chain(rest.bytes());
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

#[derive(Default)]
struct Script {
    declarations: Vec<String>,
    routes: Vec<Route>,
}

struct Route {
    method: String,
    path: String,
    handler: String,
}

impl Route {
    fn of(operation: &ApiOperation, path: String, handler: String) -> Self {
        let handler = if !operation.needs_auth {
            handler
        } else if operation.keys.is_empty() {
            format!("rest.secured({handler})")
        } else {
            let keys: Vec<_> = operation.keys.iter().map(|key| js::text(key)).collect();
            format!("rest.secured({handler}, [{}])", keys.join(", "))
        };
        Self {
            method: operation.method.clone(),
            path,
            handler,
        }
    }
}

fn success(status: u16) -> bool {
    (200..300).contains(&status)
}

/// Câu trả lời cố định: ví dụ thành công đầu tiên, không có thì dữ liệu dựng từ schema.
fn fixed(operation: &ApiOperation) -> String {
    let replies = &operation.replies;
    let chosen = replies
        .iter()
        .find(|one| success(one.status) && one.is_example)
        .or_else(|| replies.iter().find(|one| success(one.status)))
        .or_else(|| replies.first());
    let Some(reply) = chosen else {
        return "rest.reply(200)".into();
    };
    if reply.media.is_empty() || reply.status == 204 {
        return format!("rest.reply({})", reply.status);
    }
    let mut sample = reply.sample.clone();
    if !reply.is_example {
        let name = operation.path.rsplit('/').find(|one| !one.starts_with(':'));
        guess::fill(
            &mut sample,
            reply.schema.as_ref(),
            "",
            name.unwrap_or_default(),
            0,
        );
    }
    let is_json = reply.media.ends_with("json");
    let body = match &sample {
        Value::Null if !is_json => Value::from(""),
        Value::String(_) => sample,
        other if !is_json => Value::from(other.to_string()),
        _ => sample,
    };
    let body = js::literal(&body, 6);
    if reply.media == "application/json" {
        format!("rest.reply({}, {body})", reply.status)
    } else {
        format!(
            "rest.reply({}, {body}, {})",
            reply.status,
            js::text(&reply.media)
        )
    }
}

/// Chữ đặt được vào một dòng chú thích: không có gì JavaScript coi là xuống dòng.
fn comment(text: &str) -> String {
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    text.chars()
        .map(|c| if breaks(c) { ' ' } else { c })
        .collect()
}

fn written(title: &str, script: &Script) -> String {
    let title = comment(title);
    let mut parts = vec![format!(
        "// Mock sinh từ {title}. Sửa thoải mái: khi nguồn đổi, app hỏi trước khi ghi đè phần bạn đã sửa.\n\
         const http = require('http');\n\
         const rest = require('./lib/rest');"
    )];
    parts.extend(script.declarations.iter().cloned());
    let routes = script.routes.iter().map(|route| {
        let (method, path) = (comment(&route.method), comment(&route.path));
        format!(
            "  // @endpoint {method} {path}\n  [{}, {}, {}],\n",
            js::text(&route.method),
            js::text(&route.path),
            route.handler,
        )
    });
    let routes: Vec<String> = routes.collect();
    parts.push(format!("const routes = [\n{}];", routes.join("\n")));
    parts.push("http.createServer(rest.router(routes)).listen(process.env.PORT);\n".into());
    parts.join("\n\n")
}

/// `title` là tên nguồn, chỉ để ghi ở đầu file.
pub fn make(title: &str, origin: Origin<'_>, mode: MockMode) -> Made {
    let script = match origin {
        Origin::Operations(operations) => match mode {
            MockMode::Stateful => stateful::script(operations),
            MockMode::Static => {
                let routes = operations.iter().map(|one| {
                    // Mock cố định không đòi xác thực.
                    Route {
                        method: one.method.clone(),
                        path: one.path.clone(),
                        handler: fixed(one),
                    }
                });
                Script {
                    declarations: vec![],
                    routes: routes.collect(),
                }
            }
        },
        Origin::Tables(tables) => rows::script(tables),
        Origin::Cart => {
            return Made {
                name: title.to_owned(),
                main: CART.to_owned(),
                rest: REST.to_owned(),
            };
        }
    };
    Made {
        name: title.to_owned(),
        main: written(title, &script),
        rest: REST.to_owned(),
    }
}
