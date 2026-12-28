//! The outgoing body: complete, streamed, or cut off midway.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use bytes::Bytes;
use hyper::body::{Body, Frame, SizeHint};

use crate::{
    answer::ReplyBody,
    stream::{Closed, Parts},
};

pub(crate) enum Out {
    Full(Option<Bytes>),
    Stream(Parts),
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
            Self::Stream(parts) => parts
                .poll(context)
                .map(|part| part.map(|part| part.map(Frame::data))),
            Self::Cut { sent, waited, .. } => {
                if let Some(bytes) = sent.take().filter(|bytes| !bytes.is_empty()) {
                    return data(bytes);
                }
                // Yield once so what was handed over gets written before the connection closes.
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
    /// `None` when the connection has to hang.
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
