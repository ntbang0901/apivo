//! HashiCorp Vault and OpenBao: reading KV 1, KV 2 and dynamic secrets.

mod auth;
mod browse;
mod browser;
mod check;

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

/// Characters that can be written as they are in a path segment.
const PLAIN: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Engine {
    Kv1,
    Kv2,
    /// Read the path directly, for dynamic secrets.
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
    /// Empty when reading directly.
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

    /// The path to read, in Vault's API.
    fn api(&self) -> String {
        match self.engine {
            Engine::Kv1 => format!("{}/{}", self.mount, self.path),
            Engine::Kv2 => format!("{}/data/{}", self.mount, self.path),
            Engine::Raw => self.path.clone(),
        }
    }
}

/// The path already says how to read it, so Vault need not be asked.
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
            "write the location as {}<mount>:<path>",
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

    /// `path` is the path after `/v1/`, not yet encoded.
    fn url(&self, path: &str, query: &[(&str, &str)]) -> WireUrl {
        let mut url = self.base.clone();
        let segments: Vec<String> = path
            .split('/')
            .map(|segment| match segment {
                // A proxy or server might treat `..` as going up, outside the typed path.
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

    /// One call. A standby node's 307 is followed exactly once.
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
                    "cannot tell which mount \"{path}\" is in. Write it as kv2:<mount>:<path>, \
                        kv1:<mount>:<path> or raw:<path>"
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
                "a KV 1 store keeps no old versions. Remove ?version= from the location",
            ));
        }
        let version = place.version.as_deref().map(|version| ("version", version));
        let query: Vec<(&str, &str)> = version.into_iter().collect();
        let mut path = at.api();
        let mut answer = self.authed("GET", &path, &query).await?;
        // People often paste the API path, which already has the `data/` that KV 2 adds itself.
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
            // Reading a KV 2 path directly leaves the fields one level deeper.
            Engine::Raw if data["data"].is_object() && data["metadata"].is_object() => {
                &data["data"]
            }
            Engine::Kv1 | Engine::Raw => data,
        };
        if !value.is_object() {
            return Err(Trouble::missing(format!(
                "the secret at \"{path}\" has no data left; this version may have been deleted"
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

    /// Reads the answer, or says why it could not be fetched.
    fn answered(&self, answer: &Response, path: &str) -> Result<Value, Trouble> {
        let why = || {
            let said = said(answer);
            said.map(|text| format!(": {text}")).unwrap_or_default()
        };
        Err(match answer.status {
            200..=299 => {
                return serde_json::from_slice(&answer.body).map_err(|_| {
                    Trouble::other(
                        "the response is not JSON. Check that the address really is Vault",
                    )
                });
            }
            403 => Trouble::new(
                TroubleKind::Denied,
                format!(
                    "the token may not read this location, or has expired. It needs read \
                        permission on \"{path}\""
                ),
            ),
            404 => Trouble::missing(format!(
                "there is no secret at \"{path}\", or this version was deleted"
            )),
            503 => Trouble::new(
                TroubleKind::Unreachable,
                format!("Vault is sealed or in maintenance{}", why()),
            ),
            status => Trouble::other(format!("Vault returned status {status}{}", why())),
        })
    }
}

/// The address a standby node points to. Never goes from `https` down to `http`, or the token would
/// travel unencrypted.
fn base_of_redirect(next: &str, from: &WireUrl) -> Result<WireUrl, Trouble> {
    let url = url::Url::parse(next)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .filter(|url| url.scheme() == "https" || !from.is_tls())
        .ok_or_else(|| {
            Trouble::other(format!(
                "Vault redirected to an address the app does not follow: \"{next}\""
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
