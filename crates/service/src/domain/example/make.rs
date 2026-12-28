use s1post_inspect::json;
use s1post_runner::{MASK, Redactor};
use s1post_store::{
    ExampleDoc, ExampleRequest, ExampleResponse, Field, RequestDoc, Workspace, new_id,
};
use serde::{Deserialize, Serialize, de::IgnoredAny};
use ts_rs::TS;

use super::{Content, content_type, to_base64};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        history::hide::Hider,
        request::{
            Compose,
            plan::Plan,
            report::{Pair, ResponseView},
        },
    },
    values::Layer,
};

/// Longer than this asks the user: workspace files also go through Git.
const LARGE: usize = 5 * 1024 * 1024;
/// The head kept when the user chooses to truncate.
const HEAD: usize = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum KeepBody {
    Whole,
    /// The head only; binary data is not kept.
    Head,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct MakeExample {
    /// `SendReport::id` of the response still in memory.
    report: String,
    response: ResponseView,
    /// The request as sent.
    request: Compose,
    name: String,
    /// The answer when the body is too large.
    keep: Option<KeepBody>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct MadeExample {
    /// `null` when the body is too large and must be confirmed, see `large`.
    example: Option<ExampleDoc>,
    /// Places masked as secret.
    masked: usize,
    /// The binary body holds a secret so it was not kept.
    body_dropped: bool,
    large: Option<LargeBody>,
}

#[derive(Serialize, TS)]
struct LargeBody {
    size: usize,
    /// Bytes left when keeping only the head.
    head: usize,
    binary: bool,
}

/// Builds an example from a response with secrets masked. Writing it into the request is the UI's
/// job, since the request may be being edited.
pub(super) async fn make(ctx: Ctx, params: MakeExample) -> Result<MadeExample, ApiError> {
    let stored = ctx.response(&params.report)?;
    let plan = Plan::new(&ctx, &params.request).await?;
    let mut redactor = plan.redactor();
    ctx.learn_every_secret(&mut redactor).await?;
    let work = move || {
        let declared = content_type(&params.response.headers);
        let content = Content::read(declared, stored.kind, &stored.body);
        if content.size() > LARGE && params.keep.is_none() {
            return Ok(MadeExample {
                example: None,
                masked: 0,
                body_dropped: false,
                large: Some(LargeBody {
                    size: content.size(),
                    head: HEAD,
                    binary: matches!(content, Content::Bytes(_)),
                }),
            });
        }
        for secret in secrets_in(&params.response.headers) {
            redactor.hide(&secret);
        }
        let doc = &params.request.doc;
        let hider = Hider::new(&plan, doc, redactor);
        let (request, mut masked) = request(&hider, doc)?;
        let headers: Vec<_> = params
            .response
            .headers
            .iter()
            .map(|header| {
                let value = hider.header(&header.name, &header.value);
                masked += usize::from(value != header.value);
                Field::new(&header.name, &value)
            })
            .collect();
        let is_cut = content.size() > LARGE && params.keep == Some(KeepBody::Head);
        let mut response = ExampleResponse {
            status: params.response.status,
            reason: hider.name(&params.response.reason),
            headers,
            cut: is_cut,
            ..ExampleResponse::default()
        };
        let mut body_dropped = false;
        match content {
            Content::Text(text) => {
                // Mask before cutting, so a secret across the cut does not leave its first half.
                let hidden = hider.body(&text);
                masked += masks(&hidden).saturating_sub(masks(&text));
                response.body = match is_cut {
                    true => hidden[..hidden.floor_char_boundary(HEAD)].to_owned(),
                    false => readable(hidden),
                };
            }
            Content::Bytes(_) if is_cut => {}
            Content::Bytes(bytes) if hider.is_in(&bytes) => {
                body_dropped = true;
                response.cut = true;
                masked += 1;
            }
            Content::Bytes(bytes) => {
                response.base64 = true;
                response.body = to_base64(&bytes);
            }
        }
        Ok(MadeExample {
            example: Some(ExampleDoc {
                id: new_id(),
                name: hider.name(&params.name),
                request: Some(request),
                response,
                ..ExampleDoc::default()
            }),
            masked,
            body_dropped,
            large: None,
        })
    };
    tokio::task::spawn_blocking(work).await?
}

impl Ctx {
    /// Knows secret values of every environment and collection, where knowing only the selected one
    /// is not enough: a response may be saved after switching environment, and an export may hold
    /// values of unselected ones.
    pub(crate) async fn learn_every_secret(&self, redactor: &mut Redactor) -> Result<(), ApiError> {
        let read = |files: &mut Workspace| {
            let ids = files.environments().iter().chain(files.collections());
            let layers = ids.filter_map(|id| Layer::read(files, id));
            Ok(layers.chain([Layer::globals(files)]).collect::<Vec<_>>())
        };
        for layer in self.files(read).await? {
            for variable in &self.merge(&layer)?.scope.values {
                redactor.learn_variable(variable);
            }
        }
        Ok(())
    }
}

/// Values that headers mark as secret, to mask when the body repeats them.
fn secrets_in(headers: &[Pair]) -> Vec<String> {
    let names = Redactor::new();
    let secret = |header: &Pair| {
        if header.name.eq_ignore_ascii_case("set-cookie") {
            let pair = header.value.split(';').next()?;
            return Some(pair.split_once('=')?.1.to_owned());
        }
        let shown = names.field(&header.name, &header.value);
        let start = shown.strip_suffix(MASK)?;
        Some(header.value.strip_prefix(start)?.to_owned())
    };
    // Short values like `1` or `true` match too much else in the body.
    let found = headers.iter().filter_map(secret);
    found.filter(|value| value.chars().count() >= 8).collect()
}

fn request(hider: &Hider, doc: &RequestDoc) -> Result<(ExampleRequest, usize), ApiError> {
    let part = |doc: RequestDoc| ExampleRequest {
        method: doc.method,
        url: doc.url,
        params: doc.params,
        path_params: doc.path_params,
        headers: doc.headers,
        body: doc.body,
    };
    let own = part(doc.clone());
    let hidden = part(serde_json::from_value(hider.request(doc)?)?);
    let count = |request: &ExampleRequest| -> Result<usize, ApiError> {
        Ok(masks(&serde_json::to_string(request)?))
    };
    let masked = count(&hidden)?.saturating_sub(count(&own)?);
    Ok((hidden, masked))
}

/// Servers often write JSON on one line. In the file it is pretty-printed, to be readable and so
/// Git shows the right changed line.
fn readable(text: String) -> String {
    let is_json = || serde_json::from_str::<IgnoredAny>(&text).is_ok();
    if text.len() > HEAD || text.trim().contains('\n') || !is_json() {
        return text;
    }
    json::pretty(&text, "  ").unwrap_or(text)
}

fn masks(text: &str) -> usize {
    text.matches(MASK).count()
}
