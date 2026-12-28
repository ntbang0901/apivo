use std::sync::Arc;

use s1post_core::{Auth, Body, Exchange, Headers, Request};
use s1post_http::{Client, ConnectionUse, Guard, ProxyOverride, SendOptions};
use s1post_model::{Encoding, UrlDef};
use s1post_oauth::{Config, Grant, OAuthError, Token};

use super::{TokenError, TokenInfo, Tokens, moment::now};
use crate::{
    event::{Delivery, Event, Listener, Reveal, Source},
    options::AwsSource,
    plan::ItemInfo,
    session::Tools,
    vault::{Carried, HostGuard, LoginSecrets, Released, VaultSecret},
};

/// Token còn ít hơn chừng này thì làm mới trước khi gửi, để nó không hết hạn giữa đường. Mili giây.
pub(super) const MARGIN: i64 = 30_000;

/// Nơi nói chuyện với nhà cung cấp: gửi các bước lấy token bằng chính client của engine và báo từng lượt
/// ra ngoài như mọi lượt gửi khác.
#[derive(Clone)]
pub struct Desk {
    client: Client,
    user_agent: String,
    options: SendOptions,
    pub(super) listener: Arc<dyn Listener>,
    pub(super) item: Arc<ItemInfo>,
    pub(super) tokens: Arc<Tokens>,
    pub(super) aws: Option<AwsSource>,
    /// Những giá trị đã ra khỏi két, để tìm chúng trong từng lượt gửi và trong thứ sắp cất.
    released: Arc<Released>,
    /// Những mục nằm trong cách lấy token, nên mọi lượt gửi đều mang theo. Nơi cấp token phải nằm trong danh
    /// sách máy của chúng.
    held: Vec<VaultSecret>,
}

/// Cần token thế nào.
#[derive(Clone, Debug)]
pub enum Want {
    /// Token nào còn dùng được cũng được.
    Usable,
    /// Khác với giá trị này, vì server vừa từ chối nó.
    OtherThan(String),
}

impl Desk {
    pub(crate) fn new(
        tools: &Tools,
        options: SendOptions,
        listener: Arc<dyn Listener>,
        item: Arc<ItemInfo>,
        released: Arc<Released>,
        held: Vec<VaultSecret>,
    ) -> Self {
        Self {
            client: tools.client.clone(),
            user_agent: tools.config.user_agent.clone(),
            options,
            listener,
            item,
            tokens: tools.config.tokens.clone(),
            aws: tools.config.aws.clone(),
            released,
            held,
        }
    }

    /// Đi theo đúng đường mà request cần token đã chọn.
    #[must_use]
    pub fn via(mut self, proxy: Option<ProxyOverride>) -> Self {
        self.options.proxy = proxy;
        self
    }

    /// Báo những gì trong cách lấy token đến từ két.
    #[must_use]
    pub fn holding(mut self, secrets: &LoginSecrets) -> Self {
        for secret in &secrets.items {
            self.hold(secret);
        }
        for value in &secrets.computed {
            self.listener.reveal(Reveal::Secret(value));
            self.released.hide(value);
        }
        self
    }

    pub(crate) fn hold(&mut self, secret: &VaultSecret) {
        self.listener.reveal(Reveal::Secret(&secret.value));
        self.released.add(secret);
        self.held.push(secret.clone());
    }

    /// Token sắp cất là gì. Kho token nằm ngoài két, nên trong đó chỉ có tên mục chứ không có giá trị.
    pub fn info(&self, config: &Config) -> TokenInfo {
        self.released.strip(TokenInfo::of(config))
    }

    fn guard(&self, held: &[VaultSecret]) -> HostGuard {
        HostGuard {
            released: self.released.clone(),
            carried: held.iter().cloned().map(Carried::anywhere).collect(),
            signed: vec![],
        }
    }

    /// Trình duyệt sắp mở `page`, nên máy đó cũng nhận mọi thứ nằm trong địa chỉ. Chỉ một phần của cách lấy
    /// token nằm ở đó, nên phải tìm từng giá trị.
    pub fn check_page(&self, page: &str) -> Result<(), TokenError> {
        let mut request = Request {
            method: "GET".into(),
            url: UrlDef::parse(page)
                .to_wire(Encoding::Standard)
                .map_err(TokenError::failed)?,
            headers: Headers::new(),
            body: Body::empty(),
        };
        let checked = self.guard(&[]).check(&mut request, false);
        checked.map(|_| ()).map_err(|barred| {
            TokenError::failed(format!(
                "\"{}\" trong két không được phép gửi tới {}, nên trang đăng nhập chưa được mở",
                barred.secret, barred.host
            ))
        })
    }

    /// Cùng nơi lấy token nhưng báo từng lượt gửi cho người nghe khác.
    #[must_use]
    pub fn heard_by(&self, listener: Arc<dyn Listener>) -> Self {
        Self {
            listener,
            ..self.clone()
        }
    }

    /// Gửi một bước. `secrets` là những giá trị trong request mà tên ô không cho biết là bí mật.
    pub async fn send(
        &self,
        mut request: Request,
        secrets: &[&str],
    ) -> Result<Arc<Exchange>, TokenError> {
        for secret in secrets {
            let shown = Auth::new("bearer").with("token", *secret);
            self.listener.reveal(Reveal::Login(&shown));
        }
        if !request.headers.contains("User-Agent") {
            request.headers.push("User-Agent", self.user_agent.as_str());
        }
        let options = SendOptions {
            // Cookie của trang web không được lẫn vào việc lấy token.
            use_cookies: false,
            hidden_headers: vec![],
            chunked: false,
            connection: ConnectionUse::Shared,
            guard: Some(Arc::new(self.guard(&self.held))),
            ..self.options.clone()
        };
        let result: Delivery = match self.client.send(request, &options).await {
            Ok(exchange) => Ok(Arc::new(exchange)),
            Err(error) => Err(Arc::from(error)),
        };
        self.listener.on(&Event::Traffic {
            item: self.item.clone(),
            source: Source::Token,
            result: result.clone(),
        });
        result.map_err(|error| TokenError::failed(&error.error))
    }

    /// Đổi mã nhận từ trang đăng nhập lấy token.
    pub async fn redeem(
        &self,
        config: &Config,
        code: &str,
        redirect_uri: &str,
        verifier: Option<&str>,
    ) -> Result<Token, TokenError> {
        let request = config
            .code_request(code, redirect_uri, verifier)
            .map_err(TokenError::failed)?;
        let secrets: Vec<&str> = [code].into_iter().chain(verifier).collect();
        self.token(request, &secrets).await
    }

    /// Token để gửi ngay: lấy trong kho, làm mới, hoặc xin mới. Kiểu cần người đăng nhập mà không còn
    /// cách nào khác thì trả [`TokenError::LoginNeeded`].
    pub async fn obtain(&self, config: &Config, want: Want) -> Result<Token, TokenError> {
        let info = self.info(config);
        if let Some(token) = self.tokens.load(&info.key)?
            && is_enough(config, &want, &token)
        {
            return Ok(token);
        }
        // Chạy tách ra: người dùng hủy giữa lúc làm mới thì refresh token mới vẫn phải được cất, vì cái cũ
        // đã mất hiệu lực.
        let (desk, config) = (self.clone(), config.clone());
        tokio::spawn(async move {
            let tokens = desk.tokens.clone();
            let enough = |token: &Token| is_enough(&config, &want, token);
            tokens
                .once(&info, &[], enough, |saved| {
                    desk.renew(&config, &want, saved)
                })
                .await
        })
        .await
        .map_err(|_| TokenError::failed("việc lấy token bị ngắt"))?
    }

    /// Xin token mới dù token đang có còn dùng được.
    pub async fn fetch(&self, config: &Config) -> Result<Token, TokenError> {
        let request = config.direct_request().map_err(|error| match error {
            OAuthError::NeedsLogin => login_needed(config),
            error => TokenError::failed(error),
        })?;
        self.token(request, &[]).await
    }

    pub async fn refresh(&self, config: &Config, token: &Token) -> Result<Token, TokenError> {
        let request = config.refresh_request(token).map_err(TokenError::failed)?;
        let secret = token.refresh.as_deref().unwrap_or_default();
        Ok(token.renewed(self.token(request, &[secret]).await?))
    }

    async fn renew(
        &self,
        config: &Config,
        want: &Want,
        saved: Option<Token>,
    ) -> Result<Token, TokenError> {
        let Some(old) = saved.filter(|token| token.refresh.is_some()) else {
            return self.fetch(config).await;
        };
        let error = match self.refresh(config, &old).await {
            Ok(token) => return Ok(token),
            Err(error) => error,
        };
        if matches!(want, Want::Usable) && old.is_fresh(config.uses_id_token, now()) {
            let text = format!(
                "chưa làm mới được token nên dùng tạm token sắp hết hạn: {}",
                error.reason()
            );
            self.warn(text);
            return Ok(old);
        }
        if config.grant.needs_person() {
            let what = match want {
                Want::Usable => "token đã hết hạn và không làm mới được",
                Want::OtherThan(_) => "không làm mới được token",
            };
            return Err(TokenError::LoginNeeded(format!(
                "{what} ({})",
                error.reason()
            )));
        }
        self.fetch(config).await
    }

    async fn token(&self, request: Request, secrets: &[&str]) -> Result<Token, TokenError> {
        let exchange = self.send(request, secrets).await?;
        Token::read(exchange.response(), now()).map_err(TokenError::failed)
    }
}

pub(super) fn is_enough(config: &Config, want: &Want, token: &Token) -> bool {
    let uses_id = config.uses_id_token;
    match want {
        Want::OtherThan(refused) => token.value(uses_id).is_some_and(|value| value != refused),
        Want::Usable if !config.auto_refresh => true,
        Want::Usable => {
            // Không làm mới được thì dùng tới lúc hết hạn hẳn.
            let is_last = config.grant.needs_person() && token.refresh.is_none();
            let margin = if is_last { 0 } else { MARGIN };
            token.is_fresh(uses_id, now() + margin)
        }
    }
}

pub(super) fn login_needed(config: &Config) -> TokenError {
    let name = match config.grant {
        Grant::AuthorizationCode => "Authorization Code",
        Grant::AuthorizationCodePkce => "Authorization Code + PKCE",
        Grant::Implicit => "Implicit",
        Grant::DeviceCode => "Device Code",
        Grant::Password | Grant::ClientCredentials => "OAuth 2.0",
    };
    TokenError::LoginNeeded(format!(
        "kiểu {name} phải đăng nhập trên trình duyệt trước khi gửi"
    ))
}
