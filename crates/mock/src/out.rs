//! Body gửi ra ngoài: đủ, chảy dần, hoặc đứt giữa chừng.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use bytes::Bytes;
use hyper::body::{Body, Frame, SizeHint};
use tokio::sync::mpsc;

use crate::answer::ReplyBody;

/// Kết nối bị đóng mà không trả lời.
#[derive(Debug, thiserror::Error)]
#[error("đóng kết nối")]
pub(crate) struct Closed;

pub(crate) enum Out {
    Full(Option<Bytes>),
    Stream(mpsc::UnboundedReceiver<Bytes>),
    Cut {
        sent: Option<Bytes>,
        total: u64,
        waited: bool,
    },
}

impl Body for Out {
    type Data = Bytes;
    type Error = Closed;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Closed>>> {
        let data = |bytes| Poll::Ready(Some(Ok(Frame::data(bytes))));
        match self.get_mut() {
            Self::Full(body) => match body.take().filter(|bytes| !bytes.is_empty()) {
                Some(bytes) => data(bytes),
                None => Poll::Ready(None),
            },
            Self::Stream(parts) => match parts.poll_recv(context) {
                Poll::Ready(Some(bytes)) => data(bytes),
                Poll::Ready(None) => Poll::Ready(None),
                Poll::Pending => Poll::Pending,
            },
            Self::Cut { sent, waited, .. } => {
                if let Some(bytes) = sent.take().filter(|bytes| !bytes.is_empty()) {
                    return data(bytes);
                }
                // Nhường một lượt để phần đã đưa được ghi ra trước khi kết nối đóng.
                if !*waited {
                    *waited = true;
                    context.waker().wake_by_ref();
                    return Poll::Pending;
                }
                Poll::Ready(Some(Err(Closed)))
            }
        }
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Self::Full(body) => {
                SizeHint::with_exact(body.as_ref().map_or(0, |bytes| bytes.len() as u64))
            }
            Self::Cut { total, .. } => SizeHint::with_exact(*total),
            Self::Stream(_) => SizeHint::default(),
        }
    }
}

impl Out {
    /// `None` khi kết nối phải bị treo.
    pub fn of(body: ReplyBody) -> Result<Option<Self>, Closed> {
        Ok(Some(match body {
            ReplyBody::Whole(bytes) => Self::Full(Some(bytes)),
            ReplyBody::Stream(parts) => Self::Stream(parts),
            ReplyBody::Cut { sent, total } => Self::Cut {
                sent: Some(sent),
                total: total as u64,
                waited: false,
            },
            ReplyBody::Close => return Err(Closed),
            ReplyBody::Hang => return Ok(None),
        }))
    }
}
