//! Đọc cách lấy token của một request, với mọi biến đã thay.

use std::sync::Arc;

use s1post_auth::{AwsLogin, AwsSso};
use s1post_core::{Auth, value_to_text};
use s1post_http::ProxyOverride;
use s1post_model::substitute;
use s1post_oauth::{Config, KIND};
use s1post_runner::{
    Desk, ItemOutcome, Listener, LoginSecrets, Reveal, TokenInfo, Vault, aws_profile_of,
};
use s1post_store::RequestDoc;
use serde_json::Value;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        request::{Compose, plan::Plan, recorder::Recorder, rehearse, without_scripts},
        vault::{QuietVault, RunVault},
    },
};

/// Lấy khóa từ profile thì không đụng tới các ô này.
const AWS_KEYS: [&str; 3] = ["accessKey", "secretKey", "sessionToken"];

pub(crate) struct Prepared {
    /// Đã thay biến.
    pub auth: Auth,
    /// `None` khi chỉ dùng token dán sẵn.
    pub config: Option<Config>,
    /// Biến còn thiếu giá trị trong những ô mà cách lấy này dùng.
    pub missing: Vec<String>,
    pub plan: Plan,
    pub desk: Desk,
    pub recorder: Arc<Recorder>,
}

/// `send` là tên để các dòng console của việc này đi cùng nhau. `None` là chỉ xem, nên két đang khóa cũng
/// không hỏi ai.
pub(crate) async fn prepare(
    ctx: &Ctx,
    request: &Compose,
    send: Option<&str>,
) -> Result<Prepared, ApiError> {
    let Resolved {
        auth,
        login,
        plan,
        proxy,
    } = resolve(ctx, request, send.is_some()).await?;
    let config = match auth.kind.as_str() {
        KIND => Config::read(&auth).map_err(|error| ApiError::refused(error.to_string()))?,
        _ => None,
    };
    let from_profile = aws_profile_of(&auth).is_some();
    let is_used = |name: &str| match &config {
        Some(config) => config.grant.uses(name),
        None => !(from_profile && AWS_KEYS.contains(&name)),
    };
    let mut missing = vec![];
    let used = auth.params.iter().filter(|(name, _)| is_used(name));
    used.for_each(|(_, value)| find_names(value, &mut missing));
    let recorder = Arc::new(Recorder::new(ctx.clone(), send.map(str::to_owned), &plan));
    recorder.reveal(Reveal::Login(&auth));
    let runner = ctx.space()?.runner(&ctx.app)?;
    let options = plan.options(ctx);
    let desk = runner.desk(&plan.collection, &plan.target, &options, recorder.clone());
    let desk = desk.ok_or_else(|| ApiError::internal("the request just built was not found"))?;
    Ok(Prepared {
        auth,
        config,
        missing,
        desk: desk.holding(&login).via(proxy),
        plan,
        recorder,
    })
}

struct Resolved {
    auth: Auth,
    login: LoginSecrets,
    plan: Plan,
    proxy: Option<ProxyOverride>,
}

/// Xác thực mà request sẽ dùng, kể cả khi nhận từ cấp cha. `asks` là được phép hỏi người dùng mở két.
async fn resolve(ctx: &Ctx, request: &Compose, asks: bool) -> Result<Resolved, ApiError> {
    let doc = &request.doc;
    let compose = Compose {
        // Phần còn lại của request có sai thì cũng không liên quan tới việc lấy token.
        doc: RequestDoc {
            name: doc.name.clone(),
            url: "http://localhost/".into(),
            auth: doc.auth.clone(),
            settings: doc.settings.clone(),
            ..RequestDoc::default()
        },
        ..request.clone()
    };
    let mut plan = Plan::new(ctx, &compose).await?;
    without_scripts(&mut plan.collection);
    let vault: Arc<dyn Vault> = if asks {
        Arc::new(RunVault::new(ctx, plan.owner.clone(), &plan.collection))
    } else {
        Arc::new(QuietVault(ctx.clone()))
    };
    let item = rehearse(ctx, &plan, Some(vault)).await?.rehearsed()?;
    let (auth, login, proxy) = match &item.outcome {
        ItemOutcome::Preview {
            unsigned,
            login,
            proxy,
            ..
        } => (unsigned.auth.clone(), login.clone(), proxy.clone()),
        ItemOutcome::NotSent(reason) => return Err(ApiError::refused(reason.as_str())),
        _ => (None, LoginSecrets::default(), None),
    };
    Ok(Resolved {
        auth: auth.unwrap_or_else(|| Auth::new("noauth")),
        login,
        plan,
        proxy,
    })
}

/// Tên các biến còn nguyên trong phần xác thực.
fn find_names(value: &Value, names: &mut Vec<String>) {
    match value {
        Value::Array(rows) => rows.iter().for_each(|row| find_names(row, names)),
        Value::Object(row) => row.values().for_each(|value| find_names(value, names)),
        value => {
            substitute(&value_to_text(value), &|_: &str| None, names);
        }
    }
}

/// Cách lấy token cho lần đăng nhập này.
pub(super) enum Way {
    OAuth(Box<Config>),
    Aws(AwsSso),
}

impl Prepared {
    /// Token sắp lấy là gì, để cất nó.
    pub(super) fn info(&self, way: &Way) -> TokenInfo {
        match way {
            Way::OAuth(config) => self.desk.info(config),
            Way::Aws(sso) => TokenInfo::of_aws(sso),
        }
    }

    /// Cách lấy token, khi đã điền đủ để bắt đầu.
    pub(super) fn way(&self) -> Result<Way, ApiError> {
        if !self.missing.is_empty() {
            return Err(ApiError::refused(format!(
                "variables without a value: {}. Check the selected environment",
                self.missing.join(", ")
            )));
        }
        if let Some(profile) = self.desk.aws_profile(&self.auth) {
            let login = self.desk.aws_login(&profile);
            return match login.map_err(|error| ApiError::refused(error.reason()))? {
                AwsLogin::Sso(sso) => Ok(Way::Aws(sso)),
                AwsLogin::Keys(_) => Err(ApiError::refused(
                    "this profile has its own keys, so no sign-in is needed",
                )),
            };
        }
        let config = self.config.clone().ok_or_else(|| {
            ApiError::refused("this request does not use OAuth 2.0, or has no grant type selected")
        })?;
        config
            .check()
            .map_err(|error| ApiError::refused(error.to_string()))?;
        Ok(Way::OAuth(Box::new(config)))
    }
}
