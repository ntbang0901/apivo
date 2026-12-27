//! Đăng nhập trên trình duyệt: OIDC do Vault đặt, hoặc ID token từ nhà cung cấp riêng.

use std::collections::HashMap;

use s1post_core::Auth;
use s1post_oauth::{Answer, Authorization, Config as OAuth, Provider, Token, random_text};
use serde_json::{Value, json};

use super::{Vault, body_of};
use crate::{
    Browser, Trouble, VaultAuth, now,
    wire::{Wire, said},
};

pub(crate) enum Pending {
    Oidc {
        mount: String,
        state: String,
        nonce: String,
        client_nonce: String,
    },
    Jwt {
        mount: String,
        role: String,
        config: Box<OAuth>,
        authorization: Box<Authorization>,
    },
}

fn query_of(url: &str) -> HashMap<String, String> {
    url::Url::parse(url)
        .map(|url| url.query_pairs().into_owned().collect())
        .unwrap_or_default()
}

fn failed(error: impl std::fmt::Display) -> Trouble {
    Trouble::other(error.to_string())
}

impl Vault<'_> {
    pub(crate) async fn begin_browser(&self, redirect_uri: String) -> Result<Browser, Trouble> {
        match &self.config.auth {
            VaultAuth::Oidc { mount, role, .. } => {
                let mount = match mount.trim().trim_matches('/') {
                    "" => "oidc",
                    own => own,
                };
                let client_nonce = random_text(32).map_err(failed)?;
                let body = body_of(&[
                    ("role", role.trim()),
                    ("redirect_uri", &redirect_uri),
                    ("client_nonce", &client_nonce),
                ]);
                let path = format!("auth/{mount}/oidc/auth_url");
                let answer = self
                    .call("POST", &path, &[], None, Some(&body), &[&client_nonce])
                    .await?;
                let reply: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
                let url = reply["data"]["auth_url"].as_str().unwrap_or_default();
                if url.is_empty() {
                    let why = said(&answer)
                        .map(|text| format!(" ({text})"))
                        .unwrap_or_default();
                    return Err(Trouble::other(format!(
                        "Vault không đưa trang đăng nhập{why}. Thường là role chưa cho phép địa chỉ \
                         {redirect_uri}: nhờ người quản lý thêm vào allowed_redirect_uris"
                    )));
                }
                let query = query_of(url);
                let get = |name: &str| query.get(name).cloned().unwrap_or_default();
                Ok(Browser {
                    url: url.to_owned(),
                    pending: Pending::Oidc {
                        mount: mount.to_owned(),
                        state: get("state"),
                        nonce: get("nonce"),
                        client_nonce,
                    },
                    redirect_uri,
                })
            }
            VaultAuth::Jwt {
                issuer,
                client_id,
                scope,
                mount,
                role,
                ..
            } => {
                let provider = self.provider(issuer).await?;
                let mut wanted = scope.trim().to_owned();
                if !wanted.split_whitespace().any(|one| one == "openid") {
                    wanted = format!("openid {wanted}").trim_end().to_owned();
                }
                let auth = Auth::new(s1post_oauth::KIND)
                    .with("grant_type", "authorization_code_with_pkce")
                    .with("authUrl", provider.auth_url.unwrap_or_default())
                    .with("accessTokenUrl", provider.token_url.unwrap_or_default())
                    .with("clientId", client_id.trim())
                    .with("scope", wanted)
                    .with("redirect_uri", redirect_uri.as_str())
                    .with("client_authentication", "body");
                let config = OAuth::read(&auth)
                    .map_err(failed)?
                    .ok_or_else(|| Trouble::other("thiếu cấu hình đăng nhập"))?;
                let authorization =
                    Authorization::new(&config, redirect_uri.clone()).map_err(failed)?;
                let mount = match mount.trim().trim_matches('/') {
                    "" => "jwt",
                    own => own,
                };
                Ok(Browser {
                    url: authorization.url.clone(),
                    pending: Pending::Jwt {
                        mount: mount.to_owned(),
                        role: role.trim().to_owned(),
                        config: Box::new(config),
                        authorization: Box::new(authorization),
                    },
                    redirect_uri,
                })
            }
            _ => Err(Trouble::other(
                "kết nối này không đăng nhập bằng trình duyệt",
            )),
        }
    }

    async fn provider(&self, issuer: &str) -> Result<Provider, Trouble> {
        let ask = Provider::request(issuer.trim()).map_err(failed)?;
        let what = format!("GET {}", ask.url);
        let answer = self.provider_wire().send(&what, ask, &[]).await?;
        Provider::read(&answer).map_err(failed)
    }

    /// Nhà cung cấp không phải Vault nên luôn kiểm chứng chỉ, dù kết nối đã bỏ kiểm.
    fn provider_wire(&self) -> Wire<'_> {
        let mut wire = self.keeper.wire(self.store, self.sessions);
        wire.verify_tls = true;
        wire
    }

    pub(crate) async fn finish_browser(
        &self,
        browser: &Browser,
        returned: &str,
    ) -> Result<(), Trouble> {
        match &browser.pending {
            Pending::Oidc {
                mount,
                state,
                nonce,
                client_nonce,
            } => {
                let mut query = query_of(returned);
                if query.is_empty() {
                    // Trình duyệt đưa về đường dẫn không có tên máy.
                    query = query_of(&format!("http://localhost{returned}"));
                }
                let got = |name: &str| query.get(name).map(String::as_str).unwrap_or_default();
                // Kiểm trước mọi thứ khác: trang lạ cũng gọi được địa chỉ này.
                if got("state") != state {
                    return Err(Trouble::other(
                        "từ chối câu trả lời vì state không khớp: nó thuộc về một lần đăng nhập khác",
                    ));
                }
                if !got("error").is_empty() {
                    return Err(Trouble::other(format!(
                        "nhà cung cấp không cho đăng nhập: {} {}",
                        got("error"),
                        got("error_description")
                    )));
                }
                let code = got("code");
                let path = format!("auth/{mount}/oidc/callback");
                let query = [
                    ("state", state.as_str()),
                    ("nonce", nonce),
                    ("code", code),
                    ("client_nonce", client_nonce),
                ];
                let hidden = [code, client_nonce];
                let answer = self.call("GET", &path, &query, None, None, &hidden).await?;
                self.signed(&answer).map(|_| ())
            }
            Pending::Jwt {
                mount,
                role,
                config,
                authorization,
            } => {
                let answer = authorization.answer(returned, now()).map_err(failed)?;
                let token = match answer {
                    Answer::Token(token) => token,
                    Answer::Code(code) => {
                        let ask = config
                            .code_request(
                                &code,
                                &authorization.redirect_uri,
                                authorization.verifier(),
                            )
                            .map_err(failed)?;
                        let what = format!("POST {}", ask.url);
                        let wire = self.provider_wire();
                        let answer = wire.send(&what, ask, &[&code]).await?;
                        Token::read(&answer, now()).map_err(failed)?
                    }
                };
                let Some(id) = token.id else {
                    return Err(Trouble::other(
                        "nhà cung cấp không trả ID token. Kiểm tra lại scope và client",
                    ));
                };
                let mut body = json!({ "jwt": id });
                if !role.is_empty() {
                    body["role"] = json!(role);
                }
                let path = format!("auth/{mount}/login");
                self.login(&path, &body, &[&id]).await.map(|_| ())
            }
        }
    }
}
