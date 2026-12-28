//! Những mock chạy riêng cho một lần chạy collection.

use s1post_core::{Scopes, value_in_request};
use s1post_model::{Encoding, UrlDef, substitute};
use s1post_runner::Detour;
use s1post_store::RunMock;

use crate::{ApiError, AppEvent, ctx::Ctx, domain::mock};

struct Up {
    url: String,
    mock: mock::Opened,
}

/// Mỗi lần chạy mở mock của riêng nó, nên không đụng tới mock người dùng đang mở.
#[derive(Default)]
pub(super) struct Mocked(Vec<Up>);

impl Mocked {
    pub async fn start(ctx: &Ctx, mocks: &[RunMock]) -> Result<Self, ApiError> {
        let mut up = Self::default();
        for wanted in mocks {
            if wanted.url.trim().is_empty() {
                return Err(ApiError::refused(
                    "enter the base address the mock answers for",
                ));
            }
            let token = s1post_mock::running::new_token();
            let opened =
                mock::open(ctx, &wanted.mock, "run", false, token, Box::new(|| {})).await?;
            let scenario = wanted.scenario.trim();
            if !scenario.is_empty() {
                if !opened.live.plan().has_scenario(scenario) {
                    return Err(ApiError::refused(format!(
                        "mock \"{}\" has no scenario \"{scenario}\"",
                        opened.name
                    )));
                }
                opened.live.use_scenario(scenario, None);
            }
            up.0.push(Up {
                url: wanted.url.trim().to_owned(),
                mock: opened,
            });
        }
        if !up.0.is_empty() {
            ctx.emit(AppEvent::MocksChanged);
        }
        Ok(up)
    }

    /// Địa chỉ viết bằng biến được hiểu theo biến của collection đang chạy.
    pub fn detours(&self, scopes: &Scopes) -> Result<Vec<Detour>, ApiError> {
        self.0.iter().map(|up| detour(up, scopes)).collect()
    }

    pub async fn stop(self) {
        for up in self.0 {
            let mock::Opened { live, written, .. } = up.mock;
            live.stop().await;
            drop(live);
            mock::settled(written).await;
        }
    }
}

fn detour(up: &Up, scopes: &Scopes) -> Result<Detour, ApiError> {
    let lookup = |name: &str| scopes.get(name).map(value_in_request);
    let mut missing = vec![];
    let text = substitute(&up.url, &lookup, &mut missing);
    if let Some(name) = missing.first() {
        return Err(ApiError::refused(format!(
            "variable {name} in the address \"{}\" has no value, so it is unclear which address to point at the mock",
            up.url
        )));
    }
    let url = UrlDef::parse(&text)
        .to_wire(Encoding::Standard)
        .map_err(|error| {
            ApiError::refused(format!("cannot read the address \"{}\": {error}", up.url))
        })?;
    let port = up.mock.live.port();
    Ok(Detour {
        tls: url.is_tls(),
        port: url.effective_port(),
        base: url.path.trim_end_matches('/').to_owned(),
        host: url.host,
        to: ([127, 0, 0, 1], port).into(),
        name: up.mock.name.clone(),
    })
}
