//! Saved proxies: substitute and read the address right before it is needed.

use std::sync::Arc;

use s1post_core::WireUrl;
use s1post_http::{ProxyOverride, ProxyRule};
use s1post_model::{Encoding, RequestDef, UrlDef};

use super::Work;
use crate::{fill::Items, settings::RequestSettings};

/// Starts every error, so the user knows to fix it in the collection or folder settings.
const WHOSE: &str = "the proxy of this collection or folder";

impl Work<'_> {
    /// Puts the proxy into `settings`. The error is why it cannot send, so no request silently takes another route.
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
        let def = RequestDef {
            method: "GET".into(),
            headers: saved.fields().into(),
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
                "{WHOSE} has no value yet for: {}",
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
            ProxyRule::parse(&url).map_err(|reason| format!("the address of {WHOSE}: {reason}"))?;
        if !username.is_empty() {
            rule.username = Some(username);
            rule.password = Some(password);
        }
        let mut items = resolved.login.items;
        items.extend(resolved.carried.iter().map(|one| one.secret().clone()));
        items.extend(self.session.released.found_in(&filled.def));
        // A password from the vault goes to the proxy host, so that host must be allowed too.
        Items(items).check(&address(&rule)?).map_err(|barred| {
            format!(
                "“{}” from the vault may not be sent to {}, the host of {WHOSE}",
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
        .map_err(|error| format!("the address of {WHOSE} cannot be used: {error}"))
}
