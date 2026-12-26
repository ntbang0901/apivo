//! `{{$response('Đăng nhập', '$.token')}}`: lấy một phần response của request khác, và tự gửi request
//! đó khi người dùng cho phép.

use std::{
    fmt,
    sync::{Arc, PoisonError},
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use s1post_core::{Exchange, Headers, Scopes, charset};
use s1post_dynamic::expression::{Resend, ResponseRef};
use s1post_inspect::{Origins, jsonpath};
use serde::de::IgnoredAny;
use serde_json::{Deserializer, Value};

use crate::{
    event::ItemOutcome,
    item::{Finished, Turn},
    plan::{ItemInfo, Step},
    session::Session,
};

/// JSONPath trỏ tới một chỗ thì gần như xong ngay; lâu hơn thế này là biểu thức chạy mãi.
const LIMIT: Duration = Duration::from_secs(2);

/// Response mới nhất của một request, đủ để đọc một phần ra.
#[derive(Clone, Debug)]
pub struct Answer {
    pub at: SystemTime,
    pub status: u16,
    pub headers: Headers,
    pub body: String,
}

/// Nơi nhớ response từ những lần gửi trước và biết những request nằm ngoài collection này.
#[async_trait]
pub trait Responses: Send + Sync + fmt::Debug {
    /// `request` là ID, tên, hoặc `tên #đầu-của-ID`.
    async fn latest(&self, request: &str) -> Result<Option<Answer>, String>;

    /// Gửi một request không nằm trong collection đang chạy.
    async fn send(&self, request: &str) -> Result<Answer, String>;
}

impl Answer {
    pub fn of(at: SystemTime, exchange: &Exchange) -> Self {
        let response = exchange.response();
        let charset = response.headers.get("content-type").and_then(charset);
        Self {
            at,
            status: response.status,
            headers: response.headers.clone(),
            body: s1post_script::decode_text(&response.body, charset.unwrap_or_default())
                .into_owned(),
        }
    }

    /// `name` chỉ để viết câu lỗi.
    pub fn read(&self, path: &str, name: &str) -> Result<String, String> {
        if path.is_empty() {
            return Ok(self.body.clone());
        }
        if let Some(header) = path.strip_prefix("header:") {
            let value = self.headers.get(header.trim()).map(ToString::to_string);
            return value
                .ok_or_else(|| format!("response của {name} không có header {}", header.trim()));
        }
        let found = jsonpath::filter(&self.body, path, LIMIT).map_err(|error| {
            format!(
                "không đọc được {path} trong response của {name}: {}",
                error.message
            )
        })?;
        let nothing = || {
            format!(
                "response của {name} (mã {}) không có gì ở {path}",
                self.status
            )
        };
        if found.count == 0 {
            return Err(nothing());
        }
        let text = match found.origins {
            Some(Origins::List(places)) => {
                let rest = &self.body[places.first().copied().ok_or_else(nothing)?..];
                let mut values = Deserializer::from_str(rest).into_iter::<IgnoredAny>();
                values.next();
                rest[..values.byte_offset()].to_owned()
            }
            _ => found.text,
        };
        // Chuỗi thì bỏ dấu nháy; số và object giữ đúng từng chữ như server đã gửi.
        Ok(match serde_json::from_str(&text) {
            Ok(Value::String(value)) => value,
            _ => text,
        })
    }
}

impl Session {
    /// Vị trí trong `steps` của request được gọi tên. `None` khi nó không nằm trong collection này.
    fn named(&self, key: &str) -> Result<Option<usize>, String> {
        pick(key, self.steps.iter().map(|step| &*step.info))
    }

    fn remembered(&self, at: usize) -> Option<Answer> {
        let answers = self.answers.lock();
        let answers = answers.unwrap_or_else(PoisonError::into_inner);
        let (at, exchange) = answers.get(&at)?;
        Some(Answer::of(*at, exchange))
    }

    pub fn remember(&self, step: &Step, exchange: &Arc<Exchange>) {
        let answers = self.answers.lock();
        let mut answers = answers.unwrap_or_else(PoisonError::into_inner);
        answers.insert(step.info.index, (SystemTime::now(), exchange.clone()));
    }

    /// Trả về kèm kết quả của request vừa phải gửi, nếu có.
    pub async fn respond(
        self: &Arc<Self>,
        wanted: &ResponseRef,
        turn: &Turn,
        scopes: &Scopes,
    ) -> (Result<String, String>, Option<Finished>) {
        let mut sent = None;
        let answer = self.answer(wanted, turn, scopes, &mut sent).await;
        let name = plain_name(&wanted.request);
        (
            answer.and_then(|answer| answer.read(&wanted.path, name)),
            sent,
        )
    }

    async fn answer(
        self: &Arc<Self>,
        wanted: &ResponseRef,
        turn: &Turn,
        scopes: &Scopes,
        sent: &mut Option<Finished>,
    ) -> Result<Answer, String> {
        let key = wanted.request.as_str();
        let name = plain_name(key);
        let at = self.named(key)?;
        let mut latest = at.and_then(|at| self.remembered(at));
        if latest.is_none()
            && let Some(responses) = &self.responses
        {
            let id = at.map(|at| self.steps[at].info.id.clone());
            latest = responses.latest(id.as_deref().unwrap_or(key)).await?;
        }
        let is_fresh = |answer: &Answer| match wanted.resend {
            Resend::Never | Resend::Missing => true,
            Resend::Older(seconds) => {
                let age = answer.at.elapsed().unwrap_or_default();
                age.as_secs() < seconds
            }
            Resend::Always => false,
        };
        if let Some(answer) = latest.filter(is_fresh) {
            return Ok(answer);
        }
        if self.preview {
            return Err(match wanted.resend {
                Resend::Never => none_of(name),
                _ => format!("lúc gửi thật app sẽ gửi {name} trước để lấy giá trị này"),
            });
        }
        if wanted.resend == Resend::Never {
            return Err(format!(
                "{}. Gửi request đó trước, hoặc thêm 'auto' vào cuối $response để app tự gửi",
                none_of(name)
            ));
        }
        let Some(at) = at else {
            let Some(responses) = &self.responses else {
                return Err(format!(
                    "không có request nào tên \"{name}\" trong collection này"
                ));
            };
            return responses.send(key).await;
        };
        if turn.asking.contains(&at) {
            return Err(format!(
                "{name} cần response của chính request đang chờ nó, nên không request nào gửi được trước"
            ));
        }
        let turn = Turn {
            depth: turn.depth + 1,
            attempt: 1,
            asking: turn.asking.iter().copied().chain([at]).collect(),
            ..turn.clone()
        };
        let finished = Box::pin(self.perform(&self.steps[at], turn, scopes.clone())).await;
        let answer = match &finished.report.outcome {
            ItemOutcome::Answered(exchange) => Ok(Answer::of(SystemTime::now(), exchange)),
            ItemOutcome::NotSent(reason) => Err(format!("đã thử gửi {name} trước nhưng {reason}")),
            ItemOutcome::Failed(error) => Err(format!("đã thử gửi {name} trước nhưng {error}")),
            ItemOutcome::Skipped | ItemOutcome::Preview { .. } => {
                Err(format!("script của {name} đã bỏ qua lần gửi đó"))
            }
        };
        *sent = Some(finished);
        answer
    }
}

/// Bỏ phần đuôi `#đầu-của-ID` mà bộ chọn trong app ghi thêm.
pub fn plain_name(key: &str) -> &str {
    split_key(key).map_or(key, |(name, _)| name)
}

/// `Đăng nhập #0198c5a2` thành tên và phần đầu của ID.
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    let (name, id) = key.rsplit_once(" #")?;
    let is_id = id.len() >= 6 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    is_id.then_some((name, id))
}

fn none_of(name: &str) -> String {
    format!("chưa có response nào của {name} trong môi trường đang dùng")
}

/// ID thắng tên, vì tên đổi được. Trùng tên thì không đoán: lấy nhầm token của request khác khó thấy
/// hơn một câu lỗi.
pub(crate) fn pick<'a>(
    key: &str,
    items: impl Iterator<Item = &'a ItemInfo> + Clone,
) -> Result<Option<usize>, String> {
    let find = |matches: &dyn Fn(&ItemInfo) -> bool| -> Vec<usize> {
        let found = items.clone().filter(|info| matches(info));
        found.map(|info| info.index).collect()
    };
    if let Some(at) = find(&|info| info.id == key).first() {
        return Ok(Some(*at));
    }
    let mut name = key;
    if let Some((plain, id)) = split_key(key) {
        if let [only] = find(&|info| info.id.starts_with(id))[..] {
            return Ok(Some(only));
        }
        name = plain;
    }
    match find(&|info| info.name == name)[..] {
        [] => Ok(None),
        [only] => Ok(Some(only)),
        _ => Err(format!(
            "có nhiều request tên \"{name}\". Chọn lại bằng bộ chọn response để chỉ đúng một request"
        )),
    }
}
