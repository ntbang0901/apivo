use std::path::Path;

use s1post_core::{Body, Part, Request};
use s1post_exchange::snippet::{Login, PartContent, SnippetBody, SnippetPart, SnippetRequest};
use s1post_model::{BodyMode, FileSource, FormContent, FormPart, Param, RequestDef};
use s1post_runner::ItemOutcome;
use serde_json::Value;

use super::{marks::Marks, stage::Stage};
use crate::{ApiError, ctx::Ctx, domain::request::defaults};

/// Header mà thư viện nào cũng tự tính, gõ tay vào chỉ làm hỏng request.
const COUNTED: [&str; 4] = [
    "content-length",
    "connection",
    "accept-encoding",
    "transfer-encoding",
];

/// Header engine tự thêm. Người dùng tự gõ thì mới giữ.
const ADDED: [&str; 4] = ["user-agent", "accept", "cache-control", "host"];

/// Dùng khi URL sai, để vẫn dựng được header và body.
const STAND_IN_URL: &str = "http://localhost/";

pub(super) struct Built {
    pub request: SnippetRequest,
    /// Những chỗ engine không dựng được, và lời nhắc của nó.
    pub problems: Vec<String>,
    /// Tên các cookie app tự gửi kèm từ kho cookie.
    pub cookies: Vec<String>,
}

struct Drawn {
    request: Request,
    /// `false` khi phần đó sai nên phải dựng thiếu nó.
    has_body: bool,
    has_url: bool,
}

pub(super) async fn build(
    ctx: &Ctx,
    stage: &mut Stage,
    mut def: RequestDef,
    login: Option<Login>,
    marks: &Marks,
) -> Result<Built, ApiError> {
    // Cổng phải là số và giao thức phải là một trong vài tên, nên mã tạm không đi qua engine được.
    let protocol = def.url.protocol.take_if(|name| marks.is_in(name));
    let port = def.url.port.take_if(|port| marks.is_in(port));
    let (drawn, problems) = draw(ctx, stage, &def).await?;
    let url = if drawn.has_url {
        let url = &drawn.request.url;
        let mut origin = url.origin();
        if let Some(protocol) = protocol {
            origin.replace_range(..url.scheme.len(), &protocol);
        } else if def.url.protocol.is_none() && marks.is_in(&url.host) {
            // Giao thức nằm sẵn trong biến.
            origin.replace_range(..url.scheme.len() + 3, "");
        }
        if let Some(port) = port {
            origin.push(':');
            origin.push_str(&port);
        }
        origin + &url.target()
    } else {
        def.url.protocol = def.url.protocol.or(protocol);
        def.url.port = def.url.port.or(port);
        def.url.hash = None;
        def.url.text()
    };
    let body = body(&def, &drawn);
    let request = SnippetRequest {
        method: method(&drawn.request.method, marks),
        url,
        headers: headers(ctx, &def, &drawn.request, &body),
        body,
        login,
        ..transport(ctx, stage)
    };
    let cookies = if drawn.has_url && sends_cookies(ctx, stage) {
        let found = ctx.space()?.jar.matching(&drawn.request.url);
        found.into_iter().map(|cookie| cookie.name).collect()
    } else {
        vec![]
    };
    Ok(Built {
        request,
        problems,
        cookies,
    })
}

/// Dựng cả request. Hỏng thì bỏ bớt body hoặc URL cho tới khi dựng được, vì phần còn lại vẫn có ích.
async fn draw(
    ctx: &Ctx,
    stage: &mut Stage,
    def: &RequestDef,
) -> Result<(Drawn, Vec<String>), ApiError> {
    let mut problems = vec![];
    for (has_body, has_url) in [(true, true), (false, true), (true, false), (false, false)] {
        let mut def = def.clone();
        if !has_body {
            def.body = None;
        }
        if !has_url {
            def.url = s1post_model::UrlDef::parse(STAND_IN_URL);
        }
        let item = stage.run(ctx, def).await?;
        match &item.outcome {
            ItemOutcome::Preview(request) => {
                problems.extend(item.warnings.iter().cloned());
                let request = request.as_ref().clone();
                let drawn = Drawn {
                    request,
                    has_body,
                    has_url,
                };
                return Ok((drawn, problems));
            }
            ItemOutcome::NotSent(reason) if !problems.contains(reason) => {
                problems.push(reason.clone());
            }
            _ => {}
        }
    }
    Err(ApiError::internal(problems.join("; ")))
}

/// Engine viết hoa method, còn mã tạm chỉ nhận ra được khi là chữ thường.
fn method(sent: &str, marks: &Marks) -> String {
    let lower = sent.to_ascii_lowercase();
    if marks.is_in(&lower) {
        lower
    } else {
        sent.to_owned()
    }
}

fn headers(
    ctx: &Ctx,
    def: &RequestDef,
    request: &Request,
    body: &SnippetBody,
) -> Vec<(String, String)> {
    let request_id = ctx.app.settings().request_id_header.clone();
    let typed = |name: &str| {
        let mut rows = def.headers.iter().filter(|row| !row.disabled);
        rows.any(|row| row.key.trim().eq_ignore_ascii_case(name))
    };
    let is_added = |name: &str| {
        let known = |own: &str| own.eq_ignore_ascii_case(name);
        ADDED.into_iter().any(known) || known(&request_id)
    };
    let is_counted = |name: &str| COUNTED.iter().any(|own| own.eq_ignore_ascii_case(name));
    // Kiểu của multipart mang theo boundary mà chỉ thư viện mới biết.
    let is_multipart = matches!(body, SnippetBody::Multipart(_));
    let headers = request.headers.iter();
    headers
        .filter(|header| {
            let name = header.name.as_str();
            let has_boundary = is_multipart && name.eq_ignore_ascii_case("content-type");
            let is_known = typed(name) || !is_added(name);
            is_known && !is_counted(name) && !has_boundary
        })
        .map(|header| (header.name.clone(), header.value.clone()))
        .collect()
}

fn body(def: &RequestDef, drawn: &Drawn) -> SnippetBody {
    let sent = &drawn.request.body;
    // Engine bỏ body của GET và vài method khác.
    if drawn.has_body && sent.parts().is_empty() {
        return SnippetBody::None;
    }
    let Some(def) = def.body.as_ref().filter(|body| !body.disabled) else {
        return SnippetBody::None;
    };
    match &def.mode {
        Some(BodyMode::UrlEncoded) => SnippetBody::Form(fields(&def.urlencoded)),
        Some(BodyMode::FormData) => SnippetBody::Multipart(parts(&def.formdata, sent)),
        Some(BodyMode::File) => match &def.file {
            Some(FileSource::Path(path)) => SnippetBody::File(path.clone()),
            Some(FileSource::Content(_)) | None => text(sent),
        },
        Some(BodyMode::Raw | BodyMode::GraphQl) => text(sent),
        Some(BodyMode::Other(_)) | None => SnippetBody::None,
    }
}

/// Đường dẫn mở đầu bằng biến thì chưa biết là loại nào.
pub(super) fn has_relative_file(body: &SnippetBody) -> bool {
    let is_relative = |path: &str| Path::new(path).is_relative() && !path.starts_with("{{");
    match body {
        SnippetBody::File(path) => is_relative(path),
        SnippetBody::Multipart(parts) => parts.iter().any(|part| match &part.content {
            PartContent::File { path, .. } => is_relative(path),
            PartContent::Text(_) => false,
        }),
        _ => false,
    }
}

fn text(body: &Body) -> SnippetBody {
    // Body dạng chữ không có file bên trong nên đọc không thể lỗi.
    let bytes = body.read_all().unwrap_or_default();
    SnippetBody::Text(String::from_utf8_lossy(&bytes).into_owned())
}

fn fields(params: &[Param]) -> Vec<(String, String)> {
    let enabled = params.iter().filter(|param| !param.disabled);
    enabled
        .map(|param| (param.key.clone(), param.value.clone().unwrap_or_default()))
        .collect()
}

fn parts(parts: &[FormPart], sent: &Body) -> Vec<SnippetPart> {
    let mut kinds = file_kinds(sent).into_iter();
    let mut out = vec![];
    for part in parts.iter().filter(|part| !part.disabled) {
        let own_kind = part.content_type.clone().filter(|kind| !kind.is_empty());
        match &part.content {
            FormContent::Text(text) => out.push(SnippetPart {
                name: part.key.clone(),
                content: PartContent::Text(text.clone()),
                content_type: own_kind,
            }),
            FormContent::Files(paths) => out.extend(paths.iter().map(|path| {
                let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
                let name = part.file_name.clone().filter(|name| !name.is_empty());
                SnippetPart {
                    name: part.key.clone(),
                    content: PartContent::File {
                        path: path.clone(),
                        name: name.unwrap_or_else(|| base.to_owned()),
                        guessed: own_kind.is_none(),
                    },
                    content_type: kinds.next().or_else(|| own_kind.clone()),
                }
            })),
        }
    }
    out
}

/// Kiểu nội dung engine gắn cho từng file, theo thứ tự trong body.
fn file_kinds(body: &Body) -> Vec<String> {
    let mut kinds = vec![];
    let mut head = String::new();
    for part in body.parts() {
        match part {
            Part::Bytes(bytes) => head += &String::from_utf8_lossy(bytes),
            Part::File { .. } => {
                let line = head
                    .lines()
                    .rfind(|line| line.starts_with("Content-Type: "));
                let kind = line.and_then(|line| line.strip_prefix("Content-Type: "));
                kinds.push(kind.unwrap_or_default().to_owned());
                head.clear();
            }
        }
    }
    kinds
}

fn sends_cookies(ctx: &Ctx, stage: &Stage) -> bool {
    let settings = stage.settings.over(&defaults(&ctx.app.settings()));
    settings.0.get("disableCookies") != Some(&Value::Bool(true))
}

fn transport(ctx: &Ctx, stage: &Stage) -> SnippetRequest {
    let app = ctx.app.settings();
    let settings = stage.settings.over(&defaults(&app));
    let flag = |name: &str| match settings.0.get(name) {
        Some(Value::Bool(on)) => *on,
        Some(Value::String(text)) => text != "false",
        _ => true,
    };
    let limit = stage.plan.options(&app).limits.request;
    let millis = limit.map_or(0, |limit| limit.as_millis());
    SnippetRequest {
        follow_redirects: flag("followRedirects"),
        verify_tls: flag("strictSSL"),
        timeout_ms: u32::try_from(millis).unwrap_or(u32::MAX),
        http2: settings.0.get("protocolVersion") == Some(&Value::from("http2")),
        ..SnippetRequest::default()
    }
}
