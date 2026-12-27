use std::time::Duration;

use s1post_inspect::diff::{self, Answer, Answers, Body, ChangeKind, Form};
use s1post_runner::{MASK, Redactor};
use s1post_store::{CompareRules, ExampleDoc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Content, content_type, headers};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        history,
        request::report::{Pair, ResponseView},
    },
};

const LIMIT: Duration = Duration::from_secs(8);
/// Hai bản dài hơn chừng này thì khung so trên màn hình không còn mượt.
const MOST_SHOWN: usize = 2 * 1024 * 1024;

/// Một trong hai bên đem đi so.
#[derive(Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
enum CompareSide {
    /// Response còn trong bộ nhớ.
    Report {
        id: String,
        response: Box<ResponseView>,
    },
    /// Một lần gửi trong lịch sử.
    History {
        id: i64,
    },
    Example {
        example: Box<ExampleDoc>,
    },
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct CompareAnswers {
    left: CompareSide,
    right: CompareSide,
    rules: Option<CompareRules>,
    /// Trả về cả hai bản chữ để đặt cạnh nhau.
    texts: Option<bool>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum DifferenceKind {
    Added,
    Removed,
    Changed,
    Order,
}

impl From<ChangeKind> for DifferenceKind {
    fn from(kind: ChangeKind) -> Self {
        match kind {
            ChangeKind::Added => Self::Added,
            ChangeKind::Removed => Self::Removed,
            ChangeKind::Changed => Self::Changed,
            ChangeKind::Order => Self::Order,
        }
    }
}

/// Một chỗ khác nhau trong body.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct BodyDifference {
    kind: DifferenceKind,
    /// JSONPath. Trống khi so theo dòng.
    path: String,
    /// Cùng chỗ đó ở mọi phần tử của mảng.
    pattern: String,
    left: Option<String>,
    right: Option<String>,
    /// Dòng trong hai bản chữ, tính từ 1.
    left_line: Option<usize>,
    right_line: Option<usize>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct HeaderDifference {
    name: String,
    kind: DifferenceKind,
    left: Option<String>,
    right: Option<String>,
    /// Khác nhưng không tính, vì đổi theo từng lần gửi hoặc người dùng đã bỏ qua.
    ignored: bool,
    /// Giao diện che giá trị tới khi người dùng bấm xem.
    secret: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum ComparedForm {
    Json,
    /// Từng dòng chữ.
    Text,
    /// Dữ liệu nhị phân, chỉ biết giống hay khác.
    Bytes,
    /// Một bên không còn giữ body.
    Missing,
    /// Ví dụ chỉ giữ một phần body.
    Cut,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ComparedTexts {
    left: String,
    right: String,
    /// Những đoạn dòng không so, tính cả hai đầu.
    left_skipped: Vec<(usize, usize)>,
    right_skipped: Vec<(usize, usize)>,
    /// Khóa hay phần tử của bản phải đã xếp lại theo bản trái.
    rearranged: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ComparedAnswers {
    /// Tổng số chỗ khác nhau, trừ những chỗ bỏ qua.
    count: usize,
    /// `[trái, phải]` khi hai mã trạng thái khác nhau.
    status: Option<(u16, u16)>,
    headers: Vec<HeaderDifference>,
    form: ComparedForm,
    /// Số chỗ khác trong body. `changes` chỉ giữ một phần khi có quá nhiều.
    body_count: usize,
    changes: Vec<BodyDifference>,
    /// `null` khi không xin, không phải chữ, hoặc quá dài để hiện.
    texts: Option<ComparedTexts>,
    /// Số byte của hai body.
    sizes: (usize, usize),
    /// Có chỗ bị che nên không biết có khác hay không.
    masked: bool,
    /// Những dòng bỏ qua mà không hiểu được.
    unread: Vec<String>,
    /// Vì sao phải so theo dòng dù cả hai là JSON.
    problem: Option<String>,
}

struct Side {
    status: u16,
    headers: Vec<Pair>,
    body: Option<Content>,
    is_cut: bool,
}

impl Side {
    async fn read(ctx: &Ctx, side: CompareSide) -> Result<Self, ApiError> {
        let (response, body) = match side {
            CompareSide::Example { example } => {
                return Ok(Self {
                    status: example.response.status,
                    headers: headers(&example),
                    body: Some(Content::of(&example)),
                    is_cut: example.response.cut,
                });
            }
            CompareSide::Report { id, response } => {
                let stored = ctx.app.responses().get(&id);
                (*response, stored.map(|stored| stored.body.clone()))
            }
            CompareSide::History { id } => history::answer(ctx, id).await?,
        };
        let declared = content_type(&response.headers).to_owned();
        Ok(Self {
            status: response.status,
            body: body.map(|body| Content::read(&declared, response.language, &body)),
            headers: response.headers,
            is_cut: false,
        })
    }

    fn answer(&self) -> Answer<'_> {
        let pair = |header: &Pair| (header.name.clone(), header.value.clone());
        Answer {
            status: self.status,
            headers: self.headers.iter().map(pair).collect(),
            body: match &self.body {
                _ if self.is_cut => Body::Missing,
                Some(Content::Text(text)) => Body::Text(text),
                Some(Content::Bytes(bytes)) => Body::Bytes(bytes),
                None => Body::Missing,
            },
        }
    }

    fn size(&self) -> usize {
        self.body.as_ref().map_or(0, Content::size)
    }

    fn is_masked(&self) -> bool {
        let in_body = matches!(&self.body, Some(Content::Text(text)) if text.contains(MASK));
        in_body
            || self
                .headers
                .iter()
                .any(|header| header.value.contains(MASK))
    }

    fn is_secret(&self, name: &str) -> bool {
        let names = Redactor::new();
        let mut same = self
            .headers
            .iter()
            .filter(|header| header.name.eq_ignore_ascii_case(name));
        same.any(|header| header.secret || names.field(name, &header.value) != header.value)
    }
}

pub(super) async fn compare(ctx: Ctx, params: CompareAnswers) -> Result<ComparedAnswers, ApiError> {
    let CompareAnswers {
        left,
        right,
        rules,
        texts,
    } = params;
    let (left, right) = (
        Side::read(&ctx, left).await?,
        Side::read(&ctx, right).await?,
    );
    let wants_texts = texts.unwrap_or_default();
    let work = move || compared(&left, &right, rules.unwrap_or_default(), wants_texts);
    Ok(tokio::task::spawn_blocking(work).await?)
}

fn compared(left: &Side, right: &Side, rules: CompareRules, wants_texts: bool) -> ComparedAnswers {
    let rules = diff::Rules {
        key_order: rules.key_order,
        any_order: rules.any_order,
        key: rules.key.trim().to_owned(),
        ignored: rules.ignored,
        hidden: MASK.into(),
    };
    let (mut own, mut other) = (left.answer(), right.answer());
    // Ví dụ viết tay chưa ghi mã trạng thái hay header thì không có gì để so ở đó.
    if own.status == 0 || other.status == 0 {
        own.status = other.status;
    }
    if own.headers.is_empty() || other.headers.is_empty() {
        own.headers.clear();
        other.headers.clear();
    }
    let Answers {
        status_changed,
        headers,
        body,
        count,
    } = diff::answers(&own, &other, &rules, LIMIT);
    let form = match body.form {
        Form::Json => ComparedForm::Json,
        Form::Text => ComparedForm::Text,
        Form::Bytes => ComparedForm::Bytes,
        Form::Missing if left.is_cut || right.is_cut => ComparedForm::Cut,
        Form::Missing => ComparedForm::Missing,
    };
    let is_text = matches!(body.form, Form::Json | Form::Text);
    let fits = body.left.len().max(body.right.len()) <= MOST_SHOWN;
    ComparedAnswers {
        count,
        status: status_changed.then_some((left.status, right.status)),
        headers: headers
            .into_iter()
            .map(|header| HeaderDifference {
                secret: left.is_secret(&header.name) || right.is_secret(&header.name),
                name: header.name,
                kind: header.kind.into(),
                left: header.left,
                right: header.right,
                ignored: header.ignored,
            })
            .collect(),
        form,
        body_count: body.count,
        changes: body
            .changes
            .into_iter()
            .map(|change| BodyDifference {
                kind: change.kind.into(),
                path: change.path,
                pattern: change.pattern,
                left: change.left,
                right: change.right,
                left_line: change.left_line,
                right_line: change.right_line,
            })
            .collect(),
        texts: (wants_texts && is_text && fits).then_some(ComparedTexts {
            left: body.left,
            right: body.right,
            left_skipped: body.left_skipped,
            right_skipped: body.right_skipped,
            rearranged: body.rearranged,
        }),
        sizes: (left.size(), right.size()),
        masked: left.is_masked() || right.is_masked(),
        unread: body.unread,
        problem: body.problem,
    }
}
