//! Server giả chạy trên máy, trả lời bằng ví dụ đã lưu trong một collection.

mod answer;
mod code;
mod cors;
mod describe;
mod examples;
mod faults;
mod json_text;
mod kept;
mod log;
mod make;
mod out;
mod plan;
pub mod port;
mod record;
pub mod running;
mod server;
mod template;

pub use answer::{Answer, Ask, Examples, Incoming, Reply, ReplyBody, Why};
pub use code::{
    CodeEndpoint, CodeProblem, MAX_SESSION, Sessions, State, endpoints as code_endpoints,
    parse_size,
};
pub use examples::{Candidate, EndpointView, ExampleView};
pub use log::{
    CallDetail, CallKind, CallRecord, ExampleRef, KEPT_BODY, Mask, Message, MockCounts, RawCall,
    Watcher,
};
pub use make::{
    BLANK, Freshness, Made, Origin, Table, apply as apply_made, code_hash, collection_operations,
    freshness, from_source, from_spec, is_link, make, source_path, stored_path, table,
    write as write_made,
};
pub use plan::{MockError, Plan};
pub use server::{Busy, Live, MOCK_HEADER, Options, PortChoice, SCENARIO_HEADER};
