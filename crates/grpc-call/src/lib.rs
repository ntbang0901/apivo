//! Gọi gRPC thật trên kết nối HTTP/2 của app. Phần giao thức thuần ở `s1post-grpc`; biến, két và
//! xác thực do engine lo rồi đưa vào qua [`Caller`].

mod address;
mod answer;
mod call;
mod head;
mod pump;
mod record;
mod reflect;
mod view;
mod wire;

use std::{fmt, sync::Arc};

use async_trait::async_trait;
use s1post_grpc::Schema;
use s1post_runner::call::{Answer, Call, CallError, Caller};

pub use address::{Address, Reading, read as read_address};
pub use call::NO_METHOD;
pub use head::{Head, build as build_head, is_reserved, sendable};
pub use reflect::{NO_REFLECTION, ReflectFailure, reflect};
pub use view::{ClosedBy, Detail, Hint, Outcome};
pub use wire::{ConnectError, NEEDS_TLS, NOT_TLS, WEB_PAGE};

/// Các file hỏi được thành một `FileDescriptorSet`, giữ cả file mà app chưa đọc được.
pub fn descriptor_set(files: &[Vec<u8>]) -> Vec<u8> {
    let mut set = vec![];
    for file in files {
        // Trường 1 của `FileDescriptorSet`, kiểu chuỗi byte.
        set.push(0x0a);
        let mut length = file.len();
        while length >= 0x80 {
            set.push(length as u8 | 0x80);
            length >>= 7;
        }
        set.push(length as u8);
        set.extend_from_slice(file);
    }
    set
}

/// Định nghĩa của một request, do nơi gọi giữ: file `.proto` của người dùng hay bản đã hỏi server.
pub trait Schemas: Send + Sync {
    /// `None` thì lời gọi tự hỏi server ở `origin`. Lỗi là câu cho người dùng đọc.
    fn find(&self, origin: &str) -> Result<Option<Arc<Schema>>, String>;

    /// Cất mô tả vừa hỏi được từ server ở `origin`.
    fn keep(&self, origin: &str, files: &[Vec<u8>]);
}

pub struct GrpcCaller {
    schemas: Arc<dyn Schemas>,
}

impl GrpcCaller {
    pub fn new(schemas: Arc<dyn Schemas>) -> Self {
        Self { schemas }
    }
}

impl fmt::Debug for GrpcCaller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GrpcCaller")
    }
}

#[async_trait]
impl Caller for GrpcCaller {
    fn kind(&self) -> &'static str {
        "grpc"
    }

    async fn call(&self, call: Call) -> Result<Answer, CallError> {
        call::run(self.schemas.as_ref(), call).await
    }
}
