//! Makes real gRPC calls over the app's HTTP/2 connection. The pure protocol part is in `s1post-grpc`; variables,
//! the vault and authentication are handled by the engine and passed in through [`Caller`].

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

/// The fetched files as one `FileDescriptorSet`, keeping the files the app cannot read yet.
pub fn descriptor_set(files: &[Vec<u8>]) -> Vec<u8> {
    let mut set = vec![];
    for file in files {
        // Field 1 of `FileDescriptorSet`, of type bytes.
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

/// The definitions of a request, kept by the caller: the user's `.proto` files or what was asked from the server.
pub trait Schemas: Send + Sync {
    /// `None` makes the call ask the server at `origin` itself. The error is a message for the user.
    fn find(&self, origin: &str) -> Result<Option<Arc<Schema>>, String>;

    /// Stores the description just fetched from the server at `origin`.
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
