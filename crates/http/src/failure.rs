use crate::HttpError;

/// The error of one send, with what to do next.
pub(crate) struct Failure {
    pub error: HttpError,
    pub advice: Advice,
}

impl Failure {
    pub fn give_up(error: HttpError) -> Self {
        let advice = Advice::GiveUp;
        Self { error, advice }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Advice {
    GiveUp,
    /// The old connection died before the request arrived, so sending again is safe.
    Stale,
    /// The connection dropped and it is unknown whether the server got the request. Sending a POST
    /// again now could place an order twice.
    Unknown,
    /// The server said it did not process this request, so sending again is always safe.
    NotProcessed,
    /// The server requires HTTP/1.1 (`HTTP_1_1_REQUIRED`).
    UseHttp1,
}
