//! Vì sao không nhận được response, và người dùng nên làm gì tiếp.

use s1post_http::{HttpError, SendError};
use s1post_runner::{Delivery, LOGIN_NEEDED, NO_KEYS, NO_TOKEN, Redactor, Source};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::{keystore, vault};

/// Loại lỗi, để giao diện biết nên đưa ra nút nào.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    Dns,
    Connect,
    /// Không tin chứng chỉ của server.
    Certificate,
    /// Cổng này nói HTTP thường.
    NotTls,
    Tls,
    /// Chứng chỉ client còn thiếu hoặc bị từ chối.
    ClientCertificate,
    Proxy,
    Timeout,
    Redirects,
    Protocol,
    Closed,
    BodyTooLarge,
    HeadersTooLarge,
    /// URL còn sai nên chưa gửi.
    Url,
    /// Tên hoặc giá trị của một header có ký tự không gửi được.
    Header,
    /// Request còn sai ở chỗ khác nên chưa gửi.
    Invalid,
    /// File nằm ngoài thư mục của workspace.
    OutsideFile,
    File,
    /// Không đọc được file chứng chỉ đặt trong Cài đặt.
    CertificateFile,
    /// Phải có người đăng nhập trước khi gửi.
    LoginNeeded,
    /// Lấy hoặc làm mới token bị hỏng.
    Token,
    /// Giá trị trong két không được phép tới máy này, xem `Failure::barred`.
    VaultHost,
    /// Két đang khóa và người dùng không mở.
    VaultLocked,
    /// Không lấy được giá trị từ kho ngoài.
    Keystore,
    /// Kho ngoài cần đăng nhập.
    KeystoreSignIn,
    /// Còn câu hỏi dạng `{{?Mã OTP}}` chưa ai trả lời.
    Unanswered,
    #[default]
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Failure {
    pub kind: FailureKind,
    /// Mã kiểu Node, ví dụ `ECONNREFUSED`.
    pub code: String,
    pub message: String,
    /// Người dùng nên thử gì.
    pub hint: Option<String>,
    pub barred: Option<BarredView>,
    /// Kho ngoài không đưa được giá trị.
    pub keystore: Option<KeystoreFailure>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct KeystoreFailure {
    /// Tên kết nối.
    pub store: String,
    /// Tên mục trong két.
    pub item: String,
}

impl KeystoreFailure {
    /// Đọc từ câu lỗi do `domain::keystore` viết.
    fn read(reason: &str) -> Option<Self> {
        let start = [keystore::FETCH_FAILED, keystore::SIGN_IN_NEEDED]
            .into_iter()
            .find_map(|prefix| Some(reason.split_once(prefix)?.1))?;
        let (store, rest) = start.split_once('"')?;
        let (_, item) = rest.split_once("mục \"")?;
        let end = [item.find("\": "), item.find("\". ")];
        let item = &item[..end.into_iter().flatten().min()?];
        Some(Self {
            store: store.to_owned(),
            item: item.to_owned(),
        })
    }
}

/// Một mục trong két bị chặn lại vì máy nhận không có trong danh sách được phép của nó.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct BarredView {
    /// Tên mục trong két.
    pub name: String,
    /// Kèm cổng khi khác cổng mặc định.
    pub host: String,
    /// Server chuyển hướng sang máy đó, chứ không phải request được gửi thẳng tới.
    pub redirected: bool,
}

/// Những lần giá trị trong két bị giữ lại khi gửi một request, kể cả ở bước lấy token và ở request do
/// script gửi. Giống hệt nhau thì chỉ ghi một lần.
#[derive(Clone, Default)]
pub(crate) struct Barred(Vec<(Source, BarredView)>);

impl Barred {
    pub fn hear(&mut self, source: Source, result: &Delivery) {
        if let Err(error) = result
            && let Some(view) = BarredView::of(error)
            && !self.0.contains(&(source, view.clone()))
        {
            self.0.push((source, view));
        }
    }

    pub fn views(&self) -> Vec<BarredView> {
        let mut views: Vec<BarredView> = vec![];
        for (_, view) in &self.0 {
            if !views.contains(view) {
                views.push(view.clone());
            }
        }
        views
    }

    /// Lần gần nhất ở bước lấy token.
    pub fn at_login(&self) -> Option<&BarredView> {
        let mut found = self.0.iter().rev();
        let (_, view) = found.find(|(source, _)| *source == Source::Token)?;
        Some(view)
    }
}

impl BarredView {
    fn of(error: &SendError) -> Option<Self> {
        let HttpError::Barred(barred) = &error.error else {
            return None;
        };
        Some(Self {
            name: barred.secret.clone(),
            host: barred.host.clone(),
            redirected: barred.redirected,
        })
    }
}

impl Failure {
    pub fn of(error: &SendError, redactor: &Redactor) -> Self {
        let kind = kind(&error.error);
        Self {
            kind,
            code: error.error.code().into(),
            message: redactor.text(&error.error.to_string()).into_owned(),
            hint: hint(kind, &error.error).map(str::to_owned),
            barred: BarredView::of(error),
            keystore: None,
        }
    }

    pub fn not_sent(reason: &str) -> Self {
        let kind = kind_of_reason(reason);
        Self {
            kind,
            code: "NOT_SENT".into(),
            message: reason.into(),
            hint: match kind {
                FailureKind::OutsideFile => Some(
                    "Chuyển file vào thư mục của workspace, hoặc cho phép gửi file nằm ngoài."
                        .into(),
                ),
                FailureKind::Token if reason.starts_with(NO_TOKEN) => {
                    Some("Request và response của bước lấy token nằm trong console.".into())
                }
                _ => None,
            },
            barred: None,
            keystore: KeystoreFailure::read(reason),
        }
    }

    /// Không lấy được token vì nơi cấp token không có trong danh sách của mục này.
    pub fn bar(&mut self, barred: BarredView) {
        self.kind = FailureKind::VaultHost;
        self.barred = Some(barred);
        self.hint = None;
    }

    /// File chứng chỉ trong Cài đặt bị hỏng thì mọi request đều không gửi được.
    pub fn certificate_file(reason: String) -> Self {
        Self {
            kind: FailureKind::CertificateFile,
            code: "NOT_SENT".into(),
            message: reason,
            hint: Some("Sửa lại đường dẫn hoặc mật khẩu của file ở trang Chứng chỉ.".into()),
            barred: None,
            keystore: None,
        }
    }
}

fn kind(error: &HttpError) -> FailureKind {
    let code = error.code();
    match error {
        HttpError::Dns { .. } => FailureKind::Dns,
        // Engine đặt chữ "proxy" trước địa chỉ khi chính proxy là thứ không tới được.
        HttpError::Connect { address, .. } if address.starts_with("proxy ") => FailureKind::Proxy,
        HttpError::Connect { .. } => FailureKind::Connect,
        // Mã EPROTO dùng chung cho nhiều lỗi TLS, nên phải đọc cả câu.
        HttpError::Tls { reason, .. } => match code {
            _ if reason.contains("không nói TLS") => FailureKind::NotTls,
            _ if code != "EPROTO" => FailureKind::Certificate,
            _ if reason.contains("chứng chỉ client") => FailureKind::ClientCertificate,
            _ => FailureKind::Tls,
        },
        // Chỉ đường đồng bộ ghim chứng chỉ, request của người dùng thì không.
        HttpError::WrongServer { .. } => FailureKind::Certificate,
        HttpError::Proxy { .. } => FailureKind::Proxy,
        HttpError::Timeout { .. } => FailureKind::Timeout,
        HttpError::TooManyRedirects { .. } => FailureKind::Redirects,
        HttpError::Protocol(_) => FailureKind::Protocol,
        HttpError::Closed => FailureKind::Closed,
        HttpError::BodyTooLarge { .. } => FailureKind::BodyTooLarge,
        HttpError::HeadersTooLarge { .. } => FailureKind::HeadersTooLarge,
        HttpError::InvalidRequest(reason) => match code {
            "ERR_INVALID_URL" | "ERR_INVALID_PROTOCOL" | "ERR_UNESCAPED_CHARACTERS" => {
                FailureKind::Url
            }
            // Method sai cũng mang mã này, nên phải đọc cả câu.
            "ERR_INVALID_HTTP_TOKEN" | "ERR_INVALID_CHAR" if reason.contains("header") => {
                FailureKind::Header
            }
            _ => FailureKind::Invalid,
        },
        HttpError::Barred(_) => FailureKind::VaultHost,
        HttpError::File { .. } => FailureKind::File,
        // Chỉ tới đây khi dừng lúc chưa có header.
        HttpError::Stopped | HttpError::Io(_) => FailureKind::Other,
    }
}

/// Engine chỉ trả về câu chữ khi request chưa được gửi, nên phải nhận ra loại lỗi từ câu đó.
fn kind_of_reason(reason: &str) -> FailureKind {
    // Hỏi trước, vì lý do có thể kèm chữ của nhà cung cấp, và két có thể khóa ở giữa bước đăng nhập.
    if reason.contains(vault::LOCKED) {
        FailureKind::VaultLocked
    } else if reason.contains(keystore::SIGN_IN_NEEDED) {
        FailureKind::KeystoreSignIn
    } else if reason.contains(keystore::FETCH_FAILED) {
        FailureKind::Keystore
    } else if reason.contains("chưa trả lời: ") {
        FailureKind::Unanswered
    } else if reason.starts_with(LOGIN_NEEDED) {
        FailureKind::LoginNeeded
    } else if reason.starts_with(NO_TOKEN) || reason.starts_with(NO_KEYS) {
        FailureKind::Token
    } else if reason.contains(" nằm ngoài thư mục làm việc ") {
        FailureKind::OutsideFile
    } else if reason.contains("không mở được file ")
        || reason.contains(" là thư mục, không phải file")
    {
        FailureKind::File
    } else if reason.contains("URL") {
        FailureKind::Url
    } else {
        FailureKind::Invalid
    }
}

fn hint(kind: FailureKind, error: &HttpError) -> Option<&'static str> {
    Some(match kind {
        FailureKind::Dns => {
            "Kiểm tra tên miền có gõ đúng không, và máy có đang nối mạng hay VPN không."
        }
        FailureKind::Connect if error.code() == "ECONNREFUSED" => {
            "Kiểm tra server đã chạy chưa và số cổng có đúng không."
        }
        FailureKind::Connect => "Không tới được máy chủ. Kiểm tra mạng, VPN, tường lửa và proxy.",
        FailureKind::Certificate => {
            "Nếu tin server này, có thể bỏ kiểm tra chứng chỉ cho riêng request, hoặc thêm CA đã cấp nó."
        }
        FailureKind::NotTls => "Server này có vẻ không dùng TLS. Thử đổi https:// thành http://.",
        FailureKind::Tls => "Xem lại phiên bản TLS và bộ mã trong mục Cài đặt của request.",
        FailureKind::ClientCertificate => {
            "Thêm chứng chỉ client cho địa chỉ này ở trang Chứng chỉ."
        }
        FailureKind::Proxy => "Xem lại proxy trong Cài đặt.",
        FailureKind::Timeout => match error {
            HttpError::Timeout {
                connecting: true, ..
            } => "Chưa nối được tới máy chủ. Kiểm tra địa chỉ, cổng, VPN và tường lửa.",
            _ => "Server trả lời chậm hơn giới hạn đang đặt.",
        },
        FailureKind::Redirects => {
            "Server chuyển hướng vòng quanh. Tắt tự chuyển hướng để xem từng bước."
        }
        FailureKind::Protocol => "Có thể chấp nhận response sai chuẩn cho riêng request này.",
        FailureKind::Closed => "Thử gửi lại. Nếu vẫn vậy, xem log của server.",
        FailureKind::BodyTooLarge => "Tăng giới hạn dung lượng response trong Cài đặt.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::{io, time::Duration};

    use super::*;

    fn failure(error: HttpError) -> Failure {
        let error = SendError {
            error,
            hops: vec![],
        };
        Failure::of(&error, &Redactor::new())
    }

    fn tls(reason: &str) -> HttpError {
        HttpError::Tls {
            host: "a.vn".into(),
            reason: reason.into(),
        }
    }

    #[test]
    fn every_error_has_a_kind_the_screen_can_act_on() {
        use FailureKind as K;
        let connect = |address: &str| HttpError::Connect {
            address: address.into(),
            source: io::ErrorKind::ConnectionRefused.into(),
        };
        let proxy = HttpError::Proxy {
            proxy: "http://p".into(),
            reason: "407".into(),
        };
        let dns = HttpError::Dns {
            host: "a".into(),
            reason: "b".into(),
        };
        let file = HttpError::File {
            path: "a.txt".into(),
            source: io::ErrorKind::NotFound.into(),
        };
        let invalid = |reason: &str| HttpError::InvalidRequest(reason.into());
        for (error, expected) in [
            (dns, K::Dns),
            (connect("a.vn:1"), K::Connect),
            (connect("proxy http://p:1"), K::Proxy),
            (tls("tự ký (DEPTH_ZERO_SELF_SIGNED_CERT)"), K::Certificate),
            (
                tls("sai tên (ERR_TLS_CERT_ALTNAME_INVALID)"),
                K::Certificate,
            ),
            (tls("cổng này không nói TLS (EPROTO)"), K::NotTls),
            (tls("server đòi chứng chỉ client [x]"), K::ClientCertificate),
            (tls("server đóng kết nối"), K::Tls),
            (proxy, K::Proxy),
            (
                HttpError::Timeout {
                    limit: Duration::ZERO,
                    connecting: false,
                },
                K::Timeout,
            ),
            (HttpError::TooManyRedirects { max: 1 }, K::Redirects),
            (HttpError::Protocol("x".into()), K::Protocol),
            (HttpError::Closed, K::Closed),
            (HttpError::BodyTooLarge { limit: 1 }, K::BodyTooLarge),
            (HttpError::HeadersTooLarge { limit: 1 }, K::HeadersTooLarge),
            (invalid("URL thiếu tên miền (ERR_INVALID_URL)"), K::Url),
            (
                invalid("tên header sai (ERR_INVALID_HTTP_TOKEN)"),
                K::Header,
            ),
            (invalid("method sai (ERR_INVALID_HTTP_TOKEN)"), K::Invalid),
            (file, K::File),
            (HttpError::Io(io::ErrorKind::Other.into()), K::Other),
        ] {
            let shown = error.to_string();
            assert_eq!(failure(error).kind, expected, "{shown}");
        }
    }

    #[test]
    fn the_store_and_item_are_read_back_from_the_reason() {
        for reason in [
            "chưa đăng nhập kho \"Vault\" nên chưa lấy được mục \"khóa \"a\"\". Đăng nhập rồi gửi lại",
            "chưa lấy được giá trị từ kho \"Vault\" cho mục \"khóa \"a\"\": không có secret",
        ] {
            let found = Failure::not_sent(reason).keystore.unwrap();
            assert_eq!(
                (&*found.store, &*found.item),
                ("Vault", "khóa \"a\""),
                "{reason}"
            );
        }
        assert_eq!(Failure::not_sent("URL trống").keystore, None);
    }

    #[test]
    fn an_address_that_never_answers_is_not_called_a_slow_server() {
        let hint = |connecting| {
            let limit = Duration::ZERO;
            failure(HttpError::Timeout { limit, connecting })
                .hint
                .unwrap()
        };
        assert!(hint(false).contains("chậm hơn giới hạn"));
        assert!(hint(true).contains("Chưa nối được"));
    }

    #[test]
    fn the_hint_does_not_say_the_error_a_second_time() {
        let shown = failure(HttpError::Connect {
            address: "127.0.0.1:9".into(),
            source: io::ErrorKind::ConnectionRefused.into(),
        });
        assert!(
            shown.message.contains("nghe ở cổng này"),
            "{}",
            shown.message
        );
        let hint = shown.hint.unwrap();
        assert!(!hint.contains("nghe ở cổng này"), "{hint}");
    }

    #[test]
    fn a_secret_in_the_error_is_hidden() {
        let mut redactor = Redactor::new();
        redactor.hide("rat-kin.vn");
        let error = SendError {
            error: HttpError::Dns {
                host: "rat-kin.vn".into(),
                reason: "không có".into(),
            },
            hops: vec![],
        };
        let shown = Failure::of(&error, &redactor);
        assert!(!shown.message.contains("rat-kin"), "{}", shown.message);
    }
}
