//! Đường đi của một lượt gửi: qua proxy nào, TLS ra sao, phiên bản HTTP nào.

use std::time::Instant;

use s1post_core::{Connection, Headers, WireUrl};

use crate::{
    ConnectionUse, Detour, HttpError, ProxyKind, ProxyOverride, SendOptions, VersionChoice,
    client::Inner,
    h1::H1,
    h2::H2,
    net::{BoxIo, Prefixed, dial, normalize},
    pool::{Key, Lease, Wire},
    proxy::{Proxy, open_tunnel},
    tls::Alpn,
    trace::Trace,
};

pub(crate) struct Route {
    pub key: Key,
    /// Có thể ra HTTP/2, nên các request đầu tiên nên đợi nhau để dùng chung kết nối.
    pub may_share: bool,
    /// Tên nơi trả lời thay và dòng đầu của request gửi tới đó.
    pub detour: Option<(String, String)>,
}

impl Route {
    pub async fn plan(
        inner: &Inner,
        url: &WireUrl,
        headers: &Headers,
        options: &SendOptions,
        http1_only: bool,
    ) -> Result<Self, HttpError> {
        let mut proxy = match &options.proxy {
            None => inner.proxies.choose(url).await?,
            Some(ProxyOverride::Direct) => None,
            Some(ProxyOverride::Via(rule)) => Some(Proxy::new(rule)),
        };
        // Chỉ HTTP/1.1 đổi được giao thức, và proxy chuyển tiếp thì không giữ kết nối lại cho ai.
        let upgrades = options.upgrade.is_some();
        let alpn = match (options.version, options.connection) {
            _ if upgrades => Alpn::Http1,
            (VersionChoice::Http2 | VersionChoice::Http2Direct, _) => Alpn::Http2,
            // Xác thực theo kết nối (NTLM) không dùng được trên HTTP/2.
            (VersionChoice::Auto, ConnectionUse::Shared) if !http1_only => Alpn::Both,
            _ => Alpn::Http1,
        };
        let tls = url
            .is_tls()
            .then(|| inner.tls.key(url, options, alpn))
            .transpose()?;
        let cleartext_h2 =
            !upgrades && tls.is_none() && options.version == VersionChoice::Http2Direct;
        let forwarded =
            !upgrades && !cleartext_h2 && proxy.as_ref().is_some_and(|p| p.forwards(url.is_tls()));
        if let Some(proxy) = proxy.as_mut().filter(|proxy| proxy.kind == ProxyKind::Http)
            && !forwarded
        {
            proxy.typed = headers.get("Proxy-Authorization").map(str::to_owned);
        }
        let origin = (!forwarded).then(|| (normalize(&url.host), url.effective_port()));
        Ok(Self {
            detour: None,
            may_share: cleartext_h2 || tls.as_ref().is_some_and(|t| t.alpn != Alpn::Http1),
            key: Key {
                origin,
                proxy,
                tls,
                cleartext_h2,
            },
        })
    }

    /// Đường thẳng bằng HTTP thường tới nơi trả lời thay.
    pub fn direct(detour: &Detour, target: String) -> Self {
        Self {
            key: Key {
                origin: Some((detour.to.ip().to_string(), detour.to.port())),
                proxy: None,
                tls: None,
                cleartext_h2: false,
            },
            may_share: false,
            detour: Some((detour.name.clone(), target)),
        }
    }

    /// Proxy nhận request và tự gửi tiếp, thay vì mở đường hầm.
    pub fn forwarder(&self) -> Option<&Proxy> {
        self.key
            .proxy
            .as_ref()
            .filter(|_| self.key.origin.is_none())
    }

    /// `Proxy-Authorization` gõ tay đã nằm trong lệnh CONNECT, không được đi tiếp tới server.
    pub fn keeps_proxy_login(&self) -> bool {
        let tunnels = |proxy: &Proxy| proxy.kind == ProxyKind::Http;
        self.key.origin.is_some() && self.key.proxy.as_ref().is_some_and(tunnels)
    }

    /// Mở kết nối mới, ghi thời gian từng bước vào `trace`.
    pub async fn open(&self, inner: &Inner, trace: &Trace) -> Result<Lease, HttpError> {
        let resolve = &inner.resolve;
        let stream = match (&self.key.proxy, &self.key.origin) {
            (Some(proxy), _) => dial(&proxy.host, proxy.port, resolve, trace)
                .await
                .map_err(|error| via_proxy(error, proxy))?,
            (None, Some((host, port))) => dial(host, *port, resolve, trace).await?,
            (None, None) => return Err(HttpError::InvalidRequest("không rõ gửi đi đâu".into())),
        };
        let mut info = Connection {
            local: stream.local_addr().ok(),
            remote: stream.peer_addr().ok(),
            reused: false,
            proxy: self.key.proxy.as_ref().map(Proxy::label),
            tls: None,
            mock: self.detour.as_ref().map(|(name, _)| name.clone()),
        };
        let mut io: BoxIo = Box::new(stream);
        if let (Some(proxy), Some((host, port))) = (&self.key.proxy, &self.key.origin) {
            let started = Instant::now();
            let early = open_tunnel(&mut io, proxy, host, *port, resolve).await?;
            trace.with(|c| c.tcp = Some(c.tcp.unwrap_or_default() + started.elapsed()));
            trace.touch();
            if !early.is_empty() {
                // HTTP/2 không TLS thì server gửi SETTINGS ngay khi có kết nối. Còn lại client nói
                // trước, nên byte tới sớm là của proxy tự thêm.
                if !self.key.cleartext_h2 {
                    return Err(HttpError::Proxy {
                        proxy: proxy.label(),
                        reason: "gửi dữ liệu thừa sau khi mở đường hầm".into(),
                    });
                }
                io = Box::new(Prefixed::new(early, io));
            }
        }
        let host = self
            .key
            .origin
            .as_ref()
            .map_or("", |(host, _)| host.as_str());
        let mut multiplexed = self.key.cleartext_h2;
        if let Some(key) = &self.key.tls {
            let started = Instant::now();
            let result = inner.tls.handshake(io, host, key).await;
            trace.with(|c| c.tls = Some(started.elapsed()));
            trace.touch();
            let (stream, tls) = result?;
            multiplexed = tls.alpn.as_deref() == Some("h2");
            info.tls = Some(tls);
            io = Box::new(stream);
            if key.alpn == Alpn::Http2 && !multiplexed {
                trace.with(|c| c.connection = Some(info));
                return Err(HttpError::Protocol(
                    "server không hỗ trợ HTTP/2 (không chọn h2 khi bắt tay TLS)".into(),
                ));
            }
        }
        let wire = if multiplexed {
            Wire::H2(H2::start(io, host).await?)
        } else {
            Wire::H1(H1::new(io))
        };
        Ok(Lease { wire, info })
    }
}

/// Nói rõ là không tới được proxy, để người dùng không đi tìm lỗi ở server.
fn via_proxy(error: HttpError, proxy: &Proxy) -> HttpError {
    match error {
        HttpError::Connect { source, .. } => HttpError::Connect {
            address: format!("proxy {}", proxy.label()),
            source,
        },
        HttpError::Dns { host, reason } => HttpError::Dns {
            host: format!("proxy {host}"),
            reason,
        },
        other => other,
    }
}
