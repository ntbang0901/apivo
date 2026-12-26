//! Server giả chạy trên máy, trả lời bằng ví dụ đã lưu trong một collection.

mod answer;
mod cors;
mod describe;
mod examples;
mod faults;
mod json_text;
mod kept;
mod log;
mod out;
mod plan;
pub mod port;
pub mod running;
mod server;
mod template;

pub use answer::{Answer, Ask, Examples, Incoming, Reply, ReplyBody, Why};
pub use examples::{Candidate, EndpointView, ExampleView};
pub use log::{
    CallDetail, CallKind, CallRecord, ExampleRef, KEPT_BODY, Mask, Message, MockCounts, RawCall,
    Watcher,
};
pub use plan::{MockError, Plan};
pub use server::{Busy, Live, MOCK_HEADER, Options, PortChoice, SCENARIO_HEADER};
