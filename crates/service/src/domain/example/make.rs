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

/// Dài hơn thì hỏi người dùng: file của workspace còn đi qua Git.
const LARGE: usize = 5 * 1024 * 1024;
/// Phần đầu được giữ khi người dùng chọn cắt bớt.
const HEAD: usize = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum KeepBody {
    Whole,
    /// Chỉ phần đầu; dữ liệu nhị phân thì không giữ.
    Head,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct MakeExample {
    /// `SendReport::id` của response còn trong bộ nhớ.
    report: String,
    response: ResponseView,
    /// Request như lúc gửi.
    request: Compose,
    name: String,
    /// Câu trả lời khi body quá lớn.
    keep: Option<KeepBody>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct MadeExample {
    /// `null` khi body quá lớn và phải hỏi trước, xem `large`.
    example: Option<ExampleDoc>,
    /// Số chỗ đã che vì là bí mật.
    masked: usize,
    /// Body nhị phân có chứa bí mật nên không được giữ.
    body_dropped: bool,
    large: Option<LargeBody>,
}

#[derive(Serialize, TS)]
struct LargeBody {
    size: usize,
    /// Số byte còn lại nếu chỉ giữ phần đầu.
    head: usize,
    binary: bool,
}

/// Dựng ví dụ từ một response, đã che bí mật. Việc ghi vào request là của giao diện, vì request có thể
/// đang được sửa.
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
                // Che trước rồi mới cắt, để một bí mật nằm vắt qua chỗ cắt không sót lại nửa đầu.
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
    /// Biết giá trị bí mật ở mọi environment và collection, cho nơi mà chỉ biết của environment đang
    /// chọn thì chưa đủ: response có thể được lưu sau khi đổi environment, file xuất có thể chứa giá trị
    /// của môi trường không được chọn.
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

/// Giá trị mà header đã nói rõ là bí mật, để che cả khi body nhắc lại nó.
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
    // Giá trị ngắn như `1` hay `true` trùng với quá nhiều thứ khác trong body.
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

/// Server thường viết JSON liền một dòng. Trong file thì trải ra để đọc được, và để Git chỉ ra đúng dòng
/// đổi.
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
