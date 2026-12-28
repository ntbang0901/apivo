//! Mở cổng nhận câu trả lời của trình duyệt.

use std::{
    collections::HashMap,
    io,
    net::IpAddr,
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};

use s1post_mock::port::{bind, holder};
use tokio::{net::TcpListener, sync::Notify, time::sleep};

use crate::{ApiError, space::lock};

const HERE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
const HERE_V6: IpAddr = IpAddr::V6(std::net::Ipv6Addr::LOCALHOST);
/// Cổng ngẫu nhiên trống ở IPv4 vẫn có thể bận ở IPv6.
const TRIES: usize = 8;

/// Lần đăng nhập nào đang giữ cổng nào, tính cả các workspace khác vì cổng là của chung máy.
static HELD: LazyLock<Mutex<HashMap<u16, Arc<Notify>>>> = LazyLock::new(Mutex::default);
/// Lần đăng nhập bị dừng nhả cổng gần như ngay.
const LETTING_GO: Duration = Duration::from_millis(20);
const LET_GO_TRIES: usize = 50;

pub(in crate::domain) struct Door {
    pub port: u16,
    pub listeners: Vec<TcpListener>,
    stop: Arc<Notify>,
}

impl Drop for Door {
    fn drop(&mut self) {
        let mut held = lock(&HELD);
        if held
            .get(&self.port)
            .is_some_and(|stop| Arc::ptr_eq(stop, &self.stop))
        {
            held.remove(&self.port);
        }
    }
}

/// `port` trống thì lấy cổng nào còn trống. Chỉ máy này nối tới được. `stop` dừng lần đăng nhập đang xin
/// cổng: lần sau cần đúng cổng này thì dừng lần trước, vì trang đã tải lại thì không ai hủy nó nữa.
pub(in crate::domain) async fn open(
    host: &str,
    port: Option<u16>,
    stop: &Arc<Notify>,
) -> Result<Door, ApiError> {
    // Trình duyệt có thể hiểu localhost là địa chỉ IPv6.
    let addresses: &[IpAddr] = match host {
        "::1" => &[HERE_V6],
        "localhost" => &[HERE, HERE_V6],
        _ => &[HERE],
    };
    let wanted = port.unwrap_or(0);
    let before = lock(&HELD).get(&wanted).cloned();
    if let Some(before) = &before {
        before.notify_one();
    }
    let tries = match (wanted, before) {
        (0, _) => TRIES,
        (_, Some(_)) => LET_GO_TRIES,
        (_, None) => 1,
    };
    let mut last = io::Error::from(io::ErrorKind::AddrInUse);
    for round in 0..tries {
        if round > 0 && wanted != 0 {
            sleep(LETTING_GO).await;
        }
        match bind(addresses, wanted).await {
            Ok((port, listeners)) => {
                lock(&HELD).insert(port, stop.clone());
                return Ok(Door {
                    port,
                    listeners,
                    stop: stop.clone(),
                });
            }
            Err(error) => last = error,
        }
    }
    Err(ApiError::refused(match last.kind() {
        io::ErrorKind::AddrInUse => {
            let holder = tokio::task::spawn_blocking(move || holder(wanted)).await?;
            let holder = holder.unwrap_or_else(|| "another program".into());
            format!(
                "port {wanted} is in use by {holder}, so the app cannot receive the sign-in answer. \
                              Quit that program, or change the port in the callback address"
            )
        }
        io::ErrorKind::PermissionDenied => format!(
            "this machine does not let the app listen on port {wanted}. Use a port from 1024 up in the callback address"
        ),
        _ => format!("could not open port {wanted} to receive the sign-in answer: {last}"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_busy_port_is_named_together_with_its_holder() {
        let taken = TcpListener::bind((HERE, 0)).await.unwrap();
        let port = taken.local_addr().unwrap().port();
        let stop = Arc::default();
        let error = open("127.0.0.1", Some(port), &stop).await.err().unwrap();
        let expected = format!("port {port} is in use by ");
        assert!(error.message.starts_with(&expected), "{}", error.message);
        if cfg!(target_os = "macos") {
            let pid = format!("(PID {})", std::process::id());
            assert!(error.message.contains(&pid), "{}", error.message);
        }
    }

    #[tokio::test]
    async fn localhost_is_heard_on_both_addresses() {
        let door = open("localhost", None, &Arc::default()).await.unwrap();
        for listener in &door.listeners {
            assert_eq!(listener.local_addr().unwrap().port(), door.port);
            assert!(listener.local_addr().unwrap().ip().is_loopback());
        }
    }
}
