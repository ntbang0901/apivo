use s1post_core::Request;
use s1post_exchange::snippet::{Login, SnippetBody, SnippetRequest};
use s1post_model::RequestDef;
use s1post_runner::ItemOutcome;
use serde_json::Value;

use super::{body, marks::Marks, stage::Stage};
use crate::{ApiError, ctx::Ctx, domain::request::defaults};

/// Headers every library computes itself; typing them only breaks the request.
const COUNTED: [&str; 4] = [
    "content-length",
    "connection",
    "accept-encoding",
    "transfer-encoding",
];

/// Headers the engine adds itself. Kept only when the user typed them.
const ADDED: [&str; 4] = ["user-agent", "accept", "cache-control", "host"];

/// Used when the URL is wrong, so headers and body can still be built.
const STAND_IN_URL: &str = "http://localhost/";

pub(super) struct Built {
    pub request: SnippetRequest,
    /// What the engine could not build, and its notes.
    pub problems: Vec<String>,
    /// Names of cookies the app sends from the jar.
    pub cookies: Vec<String>,
    /// Names of files stored in the request.
    pub embedded: Vec<String>,
    /// See `body::unchosen`.
    pub unchosen: Option<Vec<String>>,
}

struct Drawn {
    request: Request,
    /// `false` when that part is wrong so it had to be left out.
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
    // The port must be a number and the scheme one of a few names, so placeholders cannot go
    // through the engine.
    let protocol = def.url.protocol.take_if(|name| marks.is_in(name));
    let port = def.url.port.take_if(|port| marks.is_in(port));
    let (drawn, problems) = draw(ctx, stage, &def).await?;
    let url = if drawn.has_url {
        let url = &drawn.request.url;
        let mut origin = url.origin();
        if let Some(protocol) = protocol {
            origin.replace_range(..url.scheme.len(), &protocol);
        } else if def.url.protocol.is_none() && marks.is_in(&url.host) {
            // The scheme is inside the variable.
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
    // The engine drops the body of GET and a few other methods.
    let body = if drawn.has_body && drawn.request.body.parts().is_empty() {
        SnippetBody::None
    } else {
        body::of(&def, &drawn.request.body)
    };
    let embedded = match &body {
        SnippetBody::Multipart(_) => body::embedded(&def),
        _ => vec![],
    };
    let unchosen = match &body {
        SnippetBody::None => None,
        _ => body::unchosen(&def),
    };
    let request = SnippetRequest {
        method: method(&drawn.request.method, marks),
        url,
        headers: headers(ctx, &def, &drawn.request, &body),
        body,
        login,
        ..transport(ctx, stage)
    };
    let cookies = if drawn.has_url && sends_cookies(ctx, stage) {
        let found = ctx.space()?.cookies(&ctx.app)?.matching(&drawn.request.url);
        found.into_iter().map(|cookie| cookie.name).collect()
    } else {
        vec![]
    };
    Ok(Built {
        request,
        problems,
        cookies,
        embedded,
        unchosen,
    })
}

/// Builds the whole request. On failure drops the body or URL until it builds, since the rest is
/// still useful.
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
        } else if let Some(body) = &mut def.body {
            body::stand_in_files(body);
        }
        if !has_url {
            def.url = s1post_model::UrlDef::parse(STAND_IN_URL);
        }
        let item = stage.run(ctx, def).await?;
        match &item.outcome {
            ItemOutcome::Preview { request, .. } => {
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

/// The engine uppercases methods, while placeholders are only recognised in lowercase.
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
    // A multipart type carries a boundary only the library knows.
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
    let limit = stage.plan.limits(&app).request;
    let millis = limit.map_or(0, |limit| limit.as_millis());
    SnippetRequest {
        follow_redirects: flag("followRedirects"),
        verify_tls: flag("strictSSL"),
        timeout_ms: u32::try_from(millis).unwrap_or(u32::MAX),
        http2: settings.0.get("protocolVersion") == Some(&Value::from("http2")),
        ..SnippetRequest::default()
    }
}
