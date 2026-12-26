//! Ký request theo từng kiểu xác thực.
//!
//! Crate này không gửi gì cả. Người gọi ký, gửi, rồi hỏi lại xem có phải ký và gửi lần nữa không.

mod asap;
mod aws_files;
mod aws_profile;
mod aws_signature;
mod aws_sso;
mod awsv4;
mod challenge;
mod crypto;
mod digest;
mod edgegrid;
mod hawk;
mod js_json;
mod jwt;
mod keys;
mod md4;
mod ntlm;
mod ntlm_message;
mod oauth1;
mod params;
mod query;
mod simple;
mod time;

use std::{fmt, time::SystemTime};

use s1post_core::{Auth, Request, Response};

pub use aws_profile::{AwsLogin, AwsProfile, AwsProfileInfo, list_aws_profiles, load_aws_profile};
pub use aws_sso::AwsSso;
pub use digest::DigestMemory;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("kiểu xác thực không hỗ trợ: {0}")]
    Unsupported(String),
    #[error("thiếu {0}")]
    Missing(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error("không đọc được body để ký: {0}")]
    Body(#[from] std::io::Error),
}

/// Nguồn thời gian và số ngẫu nhiên. Test truyền giá trị cố định để so chữ ký với tài liệu.
pub struct SignContext<'a> {
    pub now: SystemTime,
    /// Trả về chuỗi chữ và số có độ dài yêu cầu.
    pub nonce: &'a (dyn Fn(usize) -> String + Sync),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Response này là kết quả cuối.
    Done,
    /// Ký lại từ request gốc rồi gửi lần nữa.
    Resend,
}

/// Giữ trạng thái của một lần xác thực, ví dụ challenge của Digest và NTLM.
pub struct Signer {
    auth: Auth,
    method: Method,
}

enum Method {
    None,
    /// Kiểu không cần nhớ gì giữa các lần gửi.
    Once(fn(&Auth, &mut Request, &SignContext<'_>) -> Result<(), AuthError>),
    Digest(digest::Session),
    Ntlm(ntlm::Handshake),
}

impl Signer {
    /// `noauth` và kiểu rỗng cho ra signer không làm gì.
    pub fn new(auth: &Auth) -> Result<Self, AuthError> {
        let method = match auth.kind.as_str() {
            "" | "noauth" => Method::None,
            "basic" => Method::Once(simple::basic),
            "bearer" => Method::Once(simple::bearer),
            "apikey" => Method::Once(simple::apikey),
            "oauth2" => Method::Once(simple::oauth2),
            "jwt" => Method::Once(jwt::sign),
            "asap" => Method::Once(asap::sign),
            "hawk" => Method::Once(hawk::sign),
            "oauth1" => Method::Once(oauth1::sign),
            "awsv4" => Method::Once(awsv4::sign),
            "edgegrid" => Method::Once(edgegrid::sign),
            "digest" => Method::Digest(digest::Session::default()),
            "ntlm" => Method::Ntlm(ntlm::Handshake::default()),
            other => return Err(AuthError::Unsupported(other.to_string())),
        };
        Ok(Self {
            auth: auth.clone(),
            method,
        })
    }

    /// Ký tiếp bằng nonce mà các request khác dùng chung `memory` đã nhận được. Kiểu khác Digest thì
    /// không có gì để nhớ.
    pub fn sharing(mut self, memory: &DigestMemory) -> Self {
        if let Method::Digest(session) = &mut self.method {
            session.memory = memory.clone();
        }
        self
    }

    /// Từ đây không đọc và không ghi phần dùng chung với các request khác nữa.
    pub fn stop_sharing(&mut self) {
        if let Method::Digest(session) = &mut self.method {
            session.memory = DigestMemory::default();
        }
    }

    /// Lần gửi gần nhất đã mang chữ ký làm từ một challenge. Lượt đó được nhận rồi mà trang đích của redirect vẫn trả
    /// 401 thì ký lại không giúp gì.
    pub fn has_answered(&self) -> bool {
        match &self.method {
            Method::None | Method::Once(_) => false,
            Method::Digest(session) => session.has_signed(),
            Method::Ntlm(handshake) => matches!(handshake, ntlm::Handshake::Authenticate(_)),
        }
    }

    /// Thêm chữ ký vào request. Mỗi lần gửi lại phải gọi trên một bản sao mới của request gốc.
    ///
    /// Khi trả lỗi, request còn nguyên như lúc đưa vào nên vẫn gửi đi được.
    pub fn sign(
        &mut self,
        request: &mut Request,
        context: &SignContext<'_>,
    ) -> Result<(), AuthError> {
        match &mut self.method {
            Method::None => Ok(()),
            Method::Once(sign) => sign(&self.auth, request, context),
            Method::Digest(session) => session.sign(&self.auth, request, context),
            Method::Ntlm(handshake) => handshake.sign(&self.auth, request, context),
        }
    }

    /// Xem response để biết có phải ký lại không. Người gọi tự giới hạn số lần gửi lại.
    pub fn review(
        &mut self,
        _request: &Request,
        response: &Response,
    ) -> Result<Verdict, AuthError> {
        // Postman xem 403 như 401 vì có server trả 403 kèm challenge.
        if !matches!(response.status, 401 | 403) || self.auth.flag("disableRetryRequest") {
            return Ok(Verdict::Done);
        }
        match &mut self.method {
            Method::None | Method::Once(_) => Ok(Verdict::Done),
            Method::Digest(session) => session.review(&self.auth, response),
            Method::Ntlm(handshake) => handshake.review(&self.auth, response),
        }
    }

    /// Các lần gửi của signer này phải đi trên cùng một kết nối (NTLM).
    pub fn needs_pinned_connection(&self) -> bool {
        matches!(self.method, Method::Ntlm(_))
    }
}

/// Chỉ in tên kiểu, vì tham số chứa mật khẩu và khóa.
impl fmt::Debug for Signer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Signer")
            .field("kind", &self.auth.kind)
            .finish_non_exhaustive()
    }
}
