//! HashiCorp Vault và OpenBao: đọc KV 1, KV 2 và secret động.

mod auth;
mod browse;
mod browser;

use std::time::Duration;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use s1post_core::{Response, WireUrl};
use serde_json::{Value, json};

use crate::{
    HashiCorp, Keeper, Place, Sessions, Store, Trouble, TroubleKind,
    cache::Fetched,
    wire::{Wire, base, request, said},
};

pub(crate) use auth::status;
pub(crate) use browser::Pending;

/// Những ký tự viết thẳng được trong một đoạn đường dẫn.
const PLAIN: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Engine {
    Kv1,
    Kv2,
    /// Đọc thẳng đường dẫn, cho secret động.
    Raw,
}

impl Engine {
    fn prefix(self) -> &'static str {
        match self {
            Self::Kv1 => "kv1:",
            Self::Kv2 => "kv2:",
            Self::Raw => "raw:",
        }
    }
}

struct Located {
    engine: Engine,
    /// Trống khi đọc thẳng.
    mount: String,
    path: String,
}

impl Located {
    fn written(&self) -> String {
        match self.engine {
            Engine::Raw => format!("raw:{}", self.path),
            engine => format!("{}{}:{}", engine.prefix(), self.mount, self.path),
        }
    }

    /// Đường dẫn để đọc, theo API của Vault.
    fn api(&self) -> String {
        match self.engine {
            Engine::Kv1 => format!("{}/{}", self.mount, self.path),
            Engine::Kv2 => format!("{}/data/{}", self.mount, self.path),
            Engine::Raw => self.path.clone(),
        }
    }
}

/// Đường dẫn ghi sẵn cách đọc, không phải hỏi Vault.
fn written(path: &str) -> Option<Result<Located, Trouble>> {
    let engines = [Engine::Kv1, Engine::Kv2, Engine::Raw];
    let (engine, rest) = engines
        .into_iter()
        .find_map(|engine| Some((engine, path.strip_prefix(engine.prefix())?)))?;
    let parts = match engine {
        Engine::Raw => Some(("", rest)),
        _ => rest.split_once(':'),
    };
    Some(match parts {
        Some((mount, path)) => Ok(Located {
            engine,
            mount: mount.trim_matches('/').to_owned(),
            path: path.trim_matches('/').to_owned(),
        }),
        None => Err(Trouble::other(format!(
            "viết chỗ lấy là {}<mount>:<đường dẫn>",
            engine.prefix()
        ))),
    })
}

pub(crate) struct Vault<'a> {
    keeper: &'a Keeper,
    store: &'a Store,
    config: &'a HashiCorp,
    base: WireUrl,
    wire: Wire<'a>,
    sessions: &'a dyn Sessions,
}

impl<'a> Vault<'a> {
    pub fn new(
        keeper: &'a Keeper,
        store: &'a Store,
        config: &'a HashiCorp,
        sessions: &'a dyn Sessions,
    ) -> Result<Self, Trouble> {
        Ok(Self {
            keeper,
            store,
            config,
            base: base(&config.address)?,
            wire: keeper.wire(store, sessions),
            sessions,
        })
    }

    /// `path` là đường dẫn sau `/v1/`, chưa mã hóa.
    fn url(&self, path: &str, query: &[(&str, &str)]) -> WireUrl {
        let mut url = self.base.clone();
        let segments: Vec<String> = path
            .split('/')
            .map(|segment| match segment {
                // Proxy hay server có thể coi `..` là đi ngược lên, ra ngoài đường dẫn đã gõ.
                "." | ".." => segment.replace('.', "%2E"),
                _ => utf8_percent_encode(segment, PLAIN).to_string(),
            })
            .collect();
        let prefix = url.path.trim_end_matches('/');
        url.path = format!("{prefix}/v1/{}", segments.join("/"));
        if !query.is_empty() {
            let pairs: Vec<String> = query
                .iter()
                .map(|(name, value)| format!("{name}={}", utf8_percent_encode(value, PLAIN)))
                .collect();
            url.query = Some(pairs.join("&"));
        }
        url
    }

    /// Một lượt gọi. Node dự phòng trả 307 thì đi theo đúng một lần.
    async fn call(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        token: Option<&str>,
        body: Option<&Value>,
        hidden: &[&str],
    ) -> Result<Response, Trouble> {
        let mut headers = vec![("Accept", "application/json"), ("X-Vault-Request", "true")];
        let namespace = self.config.namespace.trim();
        if !namespace.is_empty() {
            headers.push(("X-Vault-Namespace", namespace));
        }
        let mut hidden = hidden.to_vec();
        if let Some(token) = token {
            headers.push(("X-Vault-Token", token));
            hidden.push(token);
        }
        let what = format!("{method} {path}");
        let body = body.map(|body| ("application/json", body.to_string()));
        let ask = request(method, self.url(path, query), &headers, body.clone());
        let answer = self.wire.send(&what, ask, &hidden).await?;
        if answer.status != 307 {
            return Ok(answer);
        }
        let Some(next) = answer.headers.get("Location") else {
            return Ok(answer);
        };
        let next = base_of_redirect(next, &self.base)?;
        let ask = request(method, next, &headers, body);
        self.wire.send(&what, ask, &hidden).await
    }

    async fn locate(&self, path: &str) -> Result<Located, Trouble> {
        if let Some(located) = written(path) {
            return located;
        }
        let path = path.trim_matches('/');
        let answer = self
            .authed("GET", &format!("sys/internal/ui/mounts/{path}"), &[])
            .await?;
        let unknown = || {
            Trouble::new(
                TroubleKind::Mount,
                format!(
                    "không tự biết được \"{path}\" nằm ở mount nào. Ghi rõ dạng kv2:<mount>:<đường dẫn>, \
                     kv1:<mount>:<đường dẫn> hoặc raw:<đường dẫn>"
                ),
            )
        };
        if answer.status != 200 {
            return Err(unknown());
        }
        let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
        let data = &body["data"];
        let mount = data["path"].as_str().ok_or_else(unknown)?.trim_matches('/');
        let kind = data["type"].as_str().unwrap_or_default();
        let engine = match (kind, data["options"]["version"].as_str()) {
            ("kv", Some("2")) => Engine::Kv2,
            ("kv" | "generic", _) => Engine::Kv1,
            _ => Engine::Raw,
        };
        let rest = path
            .strip_prefix(mount)
            .and_then(|rest| rest.strip_prefix('/'))
            .ok_or_else(unknown)?;
        Ok(match engine {
            Engine::Raw => Located {
                engine,
                mount: String::new(),
                path: path.to_owned(),
            },
            _ => Located {
                engine,
                mount: mount.to_owned(),
                path: rest.to_owned(),
            },
        })
    }

    pub async fn full(&self, place: &Place) -> Result<Place, Trouble> {
        let at = self.locate(&place.path).await?;
        Ok(place.with_path(at.written()))
    }

    pub async fn read(&self, place: &Place) -> Result<Fetched, Trouble> {
        let at = self.locate(&place.path).await?;
        if at.engine == Engine::Kv1 && place.version.is_some() {
            return Err(Trouble::other(
                "kho KV 1 không giữ bản cũ. Bỏ phần ?version= khỏi chỗ lấy",
            ));
        }
        let version = place.version.as_deref().map(|version| ("version", version));
        let query: Vec<(&str, &str)> = version.into_iter().collect();
        let mut path = at.api();
        let mut answer = self.authed("GET", &path, &query).await?;
        // Người dùng hay dán đường dẫn của API, có sẵn `data/` mà KV 2 tự thêm.
        if answer.status == 404
            && at.engine == Engine::Kv2
            && let Some(rest) = at.path.strip_prefix("data/")
        {
            path = format!("{}/data/{rest}", at.mount);
            answer = self.authed("GET", &path, &query).await?;
        }
        let body = self.answered(&answer, &path)?;
        let lease = body["lease_duration"]
            .as_u64()
            .filter(|seconds| *seconds > 0);
        let data = &body["data"];
        let value = match at.engine {
            Engine::Kv2 => &data["data"],
            // Đọc thẳng một đường dẫn KV 2 thì các trường còn nằm sâu thêm một lớp.
            Engine::Raw if data["data"].is_object() && data["metadata"].is_object() => {
                &data["data"]
            }
            Engine::Kv1 | Engine::Raw => data,
        };
        if !value.is_object() {
            return Err(Trouble::missing(format!(
                "secret ở \"{path}\" không còn dữ liệu, có thể bản này đã bị xóa"
            )));
        }
        let dynamic = body["lease_id"].as_str().is_some_and(|id| !id.is_empty());
        Ok(Fetched {
            value: value.clone(),
            lease: lease.map(Duration::from_secs),
            dynamic,
            volatile: false,
        })
    }

    /// Đọc câu trả lời, hoặc nói vì sao không lấy được.
    fn answered(&self, answer: &Response, path: &str) -> Result<Value, Trouble> {
        let why = || {
            let said = said(answer);
            said.map(|text| format!(": {text}")).unwrap_or_default()
        };
        Err(match answer.status {
            200..=299 => {
                return serde_json::from_slice(&answer.body).map_err(|_| {
                    Trouble::other(
                        "câu trả lời không phải JSON. Kiểm tra địa chỉ có đúng là Vault không",
                    )
                });
            }
            403 => Trouble::new(
                TroubleKind::Denied,
                format!(
                    "token không được đọc chỗ này, hoặc đã hết hạn. Cần quyền read ở \"{path}\""
                ),
            ),
            404 => Trouble::missing(format!(
                "không có secret ở \"{path}\", hoặc bản này đã bị xóa"
            )),
            503 => Trouble::new(
                TroubleKind::Unreachable,
                format!("Vault đang niêm phong hoặc bảo trì{}", why()),
            ),
            status => Trouble::other(format!("Vault trả mã {status}{}", why())),
        })
    }

    /// Kho có trả lời không, và đăng nhập được chưa.
    pub async fn check(&self) -> Result<crate::Reach, Trouble> {
        let health = [("standbyok", "true"), ("perfstandbyok", "true")];
        let answer = self
            .call("GET", "sys/health", &health, None, None, &[])
            .await?;
        match answer.status {
            200 | 429 | 472 | 473 => {}
            501 => return Err(Trouble::other("Vault này chưa được khởi tạo")),
            503 => {
                return Err(Trouble::new(
                    TroubleKind::Unreachable,
                    "Vault đang niêm phong hoặc bảo trì",
                ));
            }
            status => {
                return Err(Trouble::other(format!(
                    "địa chỉ này trả mã {status}, có vẻ không phải Vault"
                )));
            }
        }
        // Token gõ sẵn mà hỏng thì là lỗi, không phải "chưa đăng nhập": chỗ khác vẫn thấy đủ khóa nên sẽ
        // hiện là sẵn sàng.
        match self.authed("GET", "auth/token/lookup-self", &[]).await {
            Ok(answer) if answer.status == 200 => {
                let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
                let name = body["data"]["display_name"].as_str().unwrap_or_default();
                let detail = match name {
                    "" => "Liên lạc được và đã đăng nhập".to_owned(),
                    name => format!("Liên lạc được, đang đăng nhập là {name}"),
                };
                Ok(crate::Reach {
                    signed_in: true,
                    detail,
                })
            }
            Ok(answer) => Err(Trouble::other(format!(
                "liên lạc được, nhưng Vault trả mã {} khi hỏi về phiên đăng nhập",
                answer.status
            ))),
            Err(trouble)
                if trouble.kind == TroubleKind::SignIn
                    && !matches!(self.static_token(), Some(Ok(_))) =>
            {
                Ok(crate::Reach {
                    signed_in: false,
                    detail: "Liên lạc được, chưa đăng nhập".into(),
                })
            }
            Err(trouble) => Err(trouble),
        }
    }
}

/// Địa chỉ node dự phòng chỉ tới. Không đi từ `https` xuống `http`, vì token sẽ đi không mã hóa.
fn base_of_redirect(next: &str, from: &WireUrl) -> Result<WireUrl, Trouble> {
    let url = url::Url::parse(next)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .filter(|url| url.scheme() == "https" || !from.is_tls())
        .ok_or_else(|| {
            Trouble::other(format!(
                "Vault chuyển sang địa chỉ app không đi theo: \"{next}\""
            ))
        })?;
    Ok(WireUrl {
        scheme: url.scheme().to_owned(),
        username: None,
        password: None,
        host: url
            .host_str()
            .unwrap_or_default()
            .trim_matches(['[', ']'])
            .to_owned(),
        port: url.port(),
        path: url.path().to_owned(),
        query: url.query().map(str::to_owned),
        fragment: None,
    })
}

pub(super) fn body_of(value: &[(&str, &str)]) -> Value {
    let fields = value
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| ((*name).to_owned(), json!(value)));
    Value::Object(fields.collect())
}
