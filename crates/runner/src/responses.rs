//! `{{$response('Đăng nhập', '$.token')}}`: lấy một phần response của request khác, và tự gửi request
//! đó khi người dùng cho phép.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime},
};

use s1post_core::{Exchange, Headers, Scopes, charset};
use s1post_dynamic::expression::{Resend, ResponseRef};
use s1post_inspect::{Origins, jsonpath};
use serde::de::IgnoredAny;
use serde_json::{Deserializer, Value};

use crate::{
    event::{ItemOutcome, ItemReport},
    item::{Finished, Turn},
    plan::{ItemInfo, Step},
    saved::Errand,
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

/// Response của những request đã gửi kèm, chung cho mọi luồng của một lần chạy, theo ID.
#[derive(Default)]
pub(crate) struct Fetched(Mutex<HashMap<String, Seat>>);

/// Luồng nào đang gửi thì giữ khóa này. Luồng khác cần đúng response đó sẽ chờ rồi dùng chung, thay vì
/// cùng đăng nhập nhiều lần.
type Seat = Arc<tokio::sync::Mutex<Option<Answer>>>;

impl Fetched {
    fn seat(&self, id: &str) -> Seat {
        let mut seats = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seats.entry(id.to_owned()).or_default().clone()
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
        let id = at.map_or(key, |at| self.steps[at].info.id.as_str());
        let is_fresh = |answer: &Answer| match wanted.resend {
            Resend::Never | Resend::Missing => true,
            Resend::Older(seconds) => {
                let age = answer.at.elapsed().unwrap_or_default();
                age.as_secs() < seconds
            }
            Resend::Always => false,
        };
        // Response của chính vòng này thắng: đơn hàng vừa tạo ở vòng khác không phải của nó.
        let own = at.and_then(|at| self.remembered(at));
        if let Some(answer) = own.filter(is_fresh) {
            return Ok(answer);
        }
        // Chỉ request ngoài cùng mới chờ luồng khác. Request gửi kèm mà cũng chờ thì hai luồng có thể
        // giữ đúng cái luồng kia đang cần.
        let can_wait = turn.errand.waiting.len() == 1 && wanted.resend != Resend::Always;
        let seat = self.fetched.seat(id);
        let mut seat = match can_wait {
            true => Some(seat.lock().await),
            false => None,
        };
        let shared = seat.as_deref().cloned().flatten();
        let mut latest = shared.filter(is_fresh);
        if latest.is_none()
            && let Some(saved) = &self.saved_requests
        {
            latest = saved.latest(id).await?.filter(is_fresh);
        }
        if let Some(answer) = latest {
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
        turn.errand.may_grow()?;
        let answer = match at {
            Some(at) => self.fetch(at, turn, scopes, sent).await?,
            None => self.fetch_elsewhere(key, turn).await?,
        };
        if let Some(seat) = &mut seat {
            **seat = Some(answer.clone());
        }
        Ok(answer)
    }

    async fn fetch(
        self: &Arc<Self>,
        at: usize,
        turn: &Turn,
        scopes: &Scopes,
        sent: &mut Option<Finished>,
    ) -> Result<Answer, String> {
        let step = &self.steps[at];
        let name = &step.info.name;
        if turn.errand.waiting.contains(&step.info.id) {
            return Err(format!(
                "{name} cần response của chính request đang chờ nó, nên không request nào gửi được trước"
            ));
        }
        let mut turn = turn.inside(&step.info);
        turn.errand.for_token = false;
        let finished = Box::pin(self.perform(step, turn, scopes.clone())).await;
        let answer = answered(&finished.report, name);
        *sent = Some(finished);
        answer
    }

    /// Request này không nằm trong collection đang chạy.
    async fn fetch_elsewhere(&self, key: &str, turn: &Turn) -> Result<Answer, String> {
        let name = plain_name(key);
        let Some(saved) = &self.saved_requests else {
            return Err(format!(
                "không có request nào tên \"{name}\" trong collection này"
            ));
        };
        let errand = Errand {
            for_token: false,
            clock: Some(self.scripts.clock()),
            ..turn.errand.clone()
        };
        answered(&*saved.send(key, errand).await?, name)
    }
}

/// Response của request vừa phải gửi trước.
fn answered(report: &ItemReport, name: &str) -> Result<Answer, String> {
    match &report.outcome {
        ItemOutcome::Answered(exchange) => Ok(Answer::of(SystemTime::now(), exchange)),
        ItemOutcome::NotSent(reason) => Err(format!("đã thử gửi {name} trước nhưng {reason}")),
        ItemOutcome::Failed(error) => Err(format!("đã thử gửi {name} trước nhưng {error}")),
        ItemOutcome::Skipped | ItemOutcome::Called(_) | ItemOutcome::Preview { .. } => {
            Err(format!("script của {name} đã bỏ qua lần gửi đó"))
        }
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
