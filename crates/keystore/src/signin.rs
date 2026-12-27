//! Những lần đăng nhập cần người: trên trình duyệt, bằng mã thiết bị, hay gõ mã và mật khẩu.

use serde::{Deserialize, Serialize};

use crate::{AwsKeySource, Config, Keeper, Sessions, Store, Trouble, VaultAuth, aws, hashicorp};

/// Người dùng phải làm gì để đăng nhập một kết nối.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Đăng nhập trên trình duyệt, app nghe câu trả lời.
    Browser,
    /// Xác nhận một mã ngắn trên trang của AWS.
    Device,
    /// Gõ mã 6 số của thiết bị MFA.
    Code,
    Password,
    /// Dán token mới.
    Token,
    /// Dán Secret ID mới của AppRole.
    SecretId,
}

/// Một lần đăng nhập trên trình duyệt đang chờ.
pub struct Browser {
    /// Địa chỉ mở trên trình duyệt.
    pub url: String,
    pub redirect_uri: String,
    pub(crate) pending: hashicorp::Pending,
}

impl Browser {
    /// Vì sao địa chỉ trình duyệt đưa về không thuộc lần đăng nhập này. Trang lạ cũng gọi được địa chỉ
    /// callback, nên câu trả lời như vậy bị bỏ qua chứ không làm hỏng lần đang chờ.
    pub fn stray(&self, returned: &str) -> Option<String> {
        self.pending.stray(returned)
    }
}

/// Một lần đăng nhập bằng mã thiết bị đang chờ.
pub struct Device {
    /// Trang đã điền sẵn mã khi nhà cung cấp cho.
    pub url: String,
    pub code: String,
    /// Mili giây từ 1970.
    pub until: i64,
    /// Số giây giữa hai lần hỏi.
    pub interval: u64,
    pub(crate) pending: aws::Pending,
}

impl Keeper {
    /// Đăng nhập kết nối này bằng cách nào. `None` khi không có gì để đăng nhập.
    pub fn step(&self, store: &Store) -> Option<Step> {
        match &store.config {
            Config::HashiCorp(vault) => match vault.auth {
                VaultAuth::Oidc { .. } | VaultAuth::Jwt { .. } => Some(Step::Browser),
                VaultAuth::Password { .. } => Some(Step::Password),
                VaultAuth::AppRole { .. } => Some(Step::SecretId),
                VaultAuth::Token { from_file: false } => Some(Step::Token),
                // Token của lệnh `vault` thì chỉ lệnh đó thay được.
                VaultAuth::Token { from_file: true } => None,
            },
            Config::Aws(config) => {
                if !config.mfa_serial.trim().is_empty() {
                    return Some(Step::Code);
                }
                match &config.keys {
                    AwsKeySource::Profile { profile } => {
                        aws::is_sso(self, profile).then_some(Step::Device)
                    }
                    AwsKeySource::Typed { .. } => None,
                }
            }
            Config::OnePassword(_) | Config::Command(_) => None,
        }
    }

    /// Địa chỉ callback người dùng đặt cho kết nối này. Trống là để app chọn.
    pub fn redirect(store: &Store) -> Option<String> {
        let Config::HashiCorp(vault) = &store.config else {
            return None;
        };
        match &vault.auth {
            VaultAuth::Oidc { redirect, .. } => Some(match redirect.trim() {
                // Đúng địa chỉ mà lệnh `vault login` dùng, nên nơi nào cho dùng lệnh đó thì không
                // phải khai thêm gì.
                "" => "http://localhost:8250/oidc/callback".to_owned(),
                own => own.to_owned(),
            }),
            VaultAuth::Jwt { redirect, .. } => {
                Some(redirect.trim().to_owned()).filter(|own| !own.is_empty())
            }
            _ => None,
        }
    }

    pub async fn begin_browser(
        &self,
        store: &Store,
        redirect_uri: String,
        sessions: &dyn Sessions,
    ) -> Result<Browser, Trouble> {
        let Config::HashiCorp(config) = &store.config else {
            return Err(Trouble::other("kho này không đăng nhập bằng trình duyệt"));
        };
        let vault = hashicorp::Vault::new(self, store, config, sessions)?;
        vault.begin_browser(redirect_uri).await
    }

    /// `returned` là địa chỉ trình duyệt được đưa về.
    pub async fn finish_browser(
        &self,
        store: &Store,
        browser: &Browser,
        returned: &str,
        sessions: &dyn Sessions,
    ) -> Result<(), Trouble> {
        let Config::HashiCorp(config) = &store.config else {
            return Err(Trouble::other("kho này không đăng nhập bằng trình duyệt"));
        };
        if let Some(reason) = browser.stray(returned) {
            return Err(Trouble::other(reason));
        }
        let vault = hashicorp::Vault::new(self, store, config, sessions)?;
        vault.finish_browser(browser, returned).await?;
        self.forget(Some(&store.id));
        Ok(())
    }

    pub async fn begin_device(
        &self,
        store: &Store,
        sessions: &dyn Sessions,
    ) -> Result<Device, Trouble> {
        let Config::Aws(config) = &store.config else {
            return Err(Trouble::other("kho này không đăng nhập bằng mã thiết bị"));
        };
        aws::Aws::new(self, store, config, sessions)
            .begin_device()
            .await
    }

    /// Hỏi một lần xem người dùng đã xác nhận chưa. `Some` là số giây nữa hỏi lại.
    pub async fn poll_device(
        &self,
        store: &Store,
        device: &Device,
        sessions: &dyn Sessions,
    ) -> Result<Option<u64>, Trouble> {
        let Config::Aws(config) = &store.config else {
            return Err(Trouble::other("kho này không đăng nhập bằng mã thiết bị"));
        };
        let aws = aws::Aws::new(self, store, config, sessions);
        let wait = aws.poll_device(device).await?;
        if wait.is_none() {
            self.forget(Some(&store.id));
        }
        Ok(wait)
    }

    /// Đăng nhập bằng chữ người dùng gõ: mã MFA hoặc mật khẩu. Không chữ nào được giữ lại.
    pub async fn enter(
        &self,
        store: &Store,
        typed: &str,
        sessions: &dyn Sessions,
    ) -> Result<(), Trouble> {
        match &store.config {
            Config::HashiCorp(config) => {
                let vault = hashicorp::Vault::new(self, store, config, sessions)?;
                vault.enter_password(typed).await?;
            }
            Config::Aws(config) => {
                let aws = aws::Aws::new(self, store, config, sessions);
                aws.enter_code(typed).await?;
            }
            Config::OnePassword(_) | Config::Command(_) => {
                return Err(Trouble::other("kho này không có gì phải gõ"));
            }
        }
        self.forget(Some(&store.id));
        Ok(())
    }
}
