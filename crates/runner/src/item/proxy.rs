//! Proxy riêng đã lưu: thay biến rồi đọc địa chỉ, ngay trước khi cần tới nó.

use std::sync::Arc;

use s1post_core::WireUrl;
use s1post_http::{ProxyOverride, ProxyRule};
use s1post_model::{Encoding, Param, RequestDef, UrlDef};

use super::Work;
use crate::{fill::Items, settings::RequestSettings};

/// Đứng đầu mọi lỗi, để người dùng biết phải mở Cài đặt của collection hay folder mà sửa.
const WHOSE: &str = "proxy riêng của collection hoặc folder";

impl Work<'_> {
    /// Đặt proxy vào `settings`. Lỗi là lý do không gửi được, để request không lặng lẽ đi đường khác.
    pub(super) async fn route(&mut self, settings: &mut RequestSettings) -> Result<(), String> {
        self.proxy = self.chosen_proxy(settings).await;
        settings.send.proxy = self.proxy.clone()?;
        Ok(())
    }

    async fn chosen_proxy(
        &mut self,
        settings: &RequestSettings,
    ) -> Result<Option<ProxyOverride>, String> {
        let Some(saved) = &settings.saved_proxy else {
            return Ok(settings.send.proxy.clone());
        };
        let typed = [&saved.url, &saved.username, &saved.password];
        let headers = typed.map(|text| Param {
            key: "x".into(),
            value: Some(text.clone()),
            ..Param::default()
        });
        let def = RequestDef {
            method: "GET".into(),
            headers: headers.into(),
            ..RequestDef::default()
        };
        let resolved = Box::pin(self.resolve(&def, settings)).await?;
        let filled = &resolved.filled;
        if !filled.failed.is_empty() {
            return Err(format!("{WHOSE}: {}", filled.failed.join("\n")));
        }
        let missing: Vec<String> = filled
            .missing
            .iter()
            .chain(&filled.unanswered)
            .map(|name| format!("{{{{{name}}}}}"))
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "{WHOSE} còn chưa có giá trị: {}",
                missing.join(", ")
            ));
        }
        let mut texts = filled
            .def
            .headers
            .iter()
            .map(|header| header.value.clone().unwrap_or_default());
        let mut next = || texts.next().unwrap_or_default();
        let (url, username, password) = (next(), next(), next());
        let mut rule =
            ProxyRule::parse(&url).map_err(|reason| format!("địa chỉ {WHOSE} {reason}"))?;
        if !username.is_empty() {
            rule.username = Some(username);
            rule.password = Some(password);
        }
        let mut items = resolved.login.items;
        items.extend(resolved.carried.iter().map(|one| one.secret().clone()));
        items.extend(self.session.released.found_in(&filled.def));
        // Mật khẩu lấy từ két đi tới máy proxy, nên proxy cũng phải nằm trong các máy được phép.
        Items(items).check(&address(&rule)?).map_err(|barred| {
            format!(
                "mục “{}” trong két không được gửi tới {}, là máy của {WHOSE}",
                barred.secret, barred.host
            )
        })?;
        Ok(Some(ProxyOverride::Via(Arc::new(rule))))
    }
}

fn address(rule: &ProxyRule) -> Result<WireUrl, String> {
    let host = match rule.host.contains(':') {
        true => format!("[{}]", rule.host),
        false => rule.host.clone(),
    };
    UrlDef::parse(&format!("http://{host}:{}", rule.port))
        .to_wire(Encoding::Standard)
        .map_err(|error| format!("địa chỉ {WHOSE} không dùng được: {error}"))
}
