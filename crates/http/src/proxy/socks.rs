//! SOCKS4, 4a, 5 (RFC 1928, 1929) và 5h.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{Proxy, connect::Fail};
use crate::{
    ProxyKind, ResolveOverride,
    net::{BoxIo, lookup},
};

/// Đích gửi cho proxy: đã có địa chỉ, hay để proxy tự tìm.
enum Target {
    Address(IpAddr),
    Name(String),
}

pub(super) async fn connect(
    io: &mut BoxIo,
    proxy: &Proxy,
    host: &str,
    port: u16,
    overrides: &[ResolveOverride],
) -> Result<(), Fail> {
    let remote = matches!(proxy.kind, ProxyKind::Socks4a | ProxyKind::Socks5h);
    let v4_only = matches!(proxy.kind, ProxyKind::Socks4 | ProxyKind::Socks4a);
    let target = match host.parse() {
        Ok(ip) => Target::Address(ip),
        Err(_) if remote => Target::Name(host.to_owned()),
        Err(_) => {
            let found = lookup(host, port, overrides).await.map_err(Fail::Other)?;
            let is_v4 = |a: &&SocketAddr| a.is_ipv4();
            // Ưu tiên IPv4 vì proxy SOCKS thường không ra được IPv6, và tên localhost ở đây
            // là localhost của proxy.
            let address = found.addresses.iter().find(is_v4);
            let address = address.or_else(|| found.addresses.first().filter(|_| !v4_only));
            let missing = || Fail::Proxy(format!("chỉ nhận IPv4, mà {host} không có địa chỉ IPv4"));
            Target::Address(address.ok_or_else(missing)?.ip())
        }
    };
    if v4_only {
        socks4(io, proxy, target, port).await
    } else {
        socks5(io, proxy, target, port).await
    }
}

async fn socks4(io: &mut BoxIo, proxy: &Proxy, target: Target, port: u16) -> Result<(), Fail> {
    let user = proxy.username.as_deref().unwrap_or_default();
    if user.contains('\0') {
        return Err(Fail::Proxy("tên đăng nhập không hợp lệ".into()));
    }
    // 0.0.0.1 là dấu hiệu của 4a: tên miền nằm ở cuối.
    let (ip, name) = match target {
        Target::Address(IpAddr::V4(ip)) => (ip, None),
        Target::Address(IpAddr::V6(_)) => {
            return Err(Fail::Proxy("SOCKS4 không nối được tới địa chỉ IPv6".into()));
        }
        Target::Name(name) => (Ipv4Addr::new(0, 0, 0, 1), Some(name)),
    };
    let mut message = vec![4, 1];
    message.extend(port.to_be_bytes());
    message.extend(ip.octets());
    message.extend(user.as_bytes());
    message.push(0);
    if let Some(name) = name {
        message.extend(name.as_bytes());
        message.push(0);
    }
    io.write_all(&message).await?;
    io.flush().await?;
    let mut reply = [0; 8];
    io.read_exact(&mut reply).await?;
    match reply[1] {
        90 => Ok(()),
        92 | 93 => Err(Fail::Proxy("từ chối tên đăng nhập".into())),
        91 => Err(Fail::Proxy("từ chối, hoặc không nối được tới đích".into())),
        code => Err(Fail::Proxy(format!(
            "trả lời mã lạ {code}, có thể đây không phải SOCKS4"
        ))),
    }
}

async fn socks5(io: &mut BoxIo, proxy: &Proxy, target: Target, port: u16) -> Result<(), Fail> {
    let has_login = proxy.username.is_some();
    io.write_all(if has_login { &[5, 2, 0, 2] } else { &[5, 1, 0] })
        .await?;
    io.flush().await?;
    let mut choice = [0; 2];
    io.read_exact(&mut choice).await?;
    match choice {
        [5, 0] => {}
        [5, 2] if has_login => login(io, proxy).await?,
        [5, 2 | 0xff] => {
            return Err(Fail::Proxy(if has_login {
                "không nhận cách đăng nhập bằng tên và mật khẩu".into()
            } else {
                "đòi tên và mật khẩu".into()
            }));
        }
        _ => {
            return Err(Fail::Proxy(
                "trả lời sai, có thể đây không phải SOCKS5".into(),
            ));
        }
    }

    let mut message = vec![5, 1, 0];
    match target {
        Target::Address(IpAddr::V4(ip)) => {
            message.push(1);
            message.extend(ip.octets());
        }
        Target::Address(IpAddr::V6(ip)) => {
            message.push(4);
            message.extend(ip.octets());
        }
        Target::Name(name) => {
            message.push(3);
            message.push(short_len(&name, "tên miền")?);
            message.extend(name.as_bytes());
        }
    }
    message.extend(port.to_be_bytes());
    io.write_all(&message).await?;
    io.flush().await?;

    let mut reply = [0; 4];
    io.read_exact(&mut reply).await?;
    if reply[1] != 0 {
        return Err(Fail::Proxy(refusal(reply[1])));
    }
    // Địa chỉ mà proxy dùng để nối ra; phải đọc hết để không lẫn vào dữ liệu sau.
    let address_len = match reply[3] {
        1 => 4,
        4 => 16,
        3 => io.read_u8().await? as usize,
        _ => return Err(Fail::Proxy("trả lời sai chuẩn SOCKS5".into())),
    };
    let mut rest = vec![0; address_len + 2];
    io.read_exact(&mut rest).await?;
    Ok(())
}

async fn login(io: &mut BoxIo, proxy: &Proxy) -> Result<(), Fail> {
    let mut message = vec![1];
    let password = proxy.password.as_deref().unwrap_or_default();
    for (text, what) in [
        (
            proxy.username.as_deref().unwrap_or_default(),
            "tên đăng nhập",
        ),
        (password, "mật khẩu"),
    ] {
        message.push(short_len(text, what)?);
        message.extend(text.as_bytes());
    }
    io.write_all(&message).await?;
    io.flush().await?;
    let mut reply = [0; 2];
    io.read_exact(&mut reply).await?;
    if reply[1] == 0 {
        Ok(())
    } else {
        Err(Fail::Proxy(
            "không chấp nhận tên và mật khẩu đã nhập".into(),
        ))
    }
}

fn short_len(text: &str, what: &str) -> Result<u8, Fail> {
    let too_long = |_| Fail::Proxy(format!("{what} dài quá 255 byte"));
    u8::try_from(text.len()).map_err(too_long)
}

fn refusal(code: u8) -> String {
    match code {
        2 => "quy tắc của proxy không cho nối tới đích này".into(),
        3 => "không tới được mạng của đích".into(),
        4 => "không tới được đích, hoặc không tìm thấy tên miền".into(),
        5 => "đích từ chối kết nối".into(),
        6 => "nối tới đích quá lâu".into(),
        8 => "không hỗ trợ loại địa chỉ này".into(),
        code => format!("không nối được tới đích (mã {code})"),
    }
}
