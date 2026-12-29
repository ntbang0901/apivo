//! A local mock server answering with the examples saved in a collection.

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
mod stream;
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
    BLANK, DATASET_GONE, DatasetPick, Fetched, Freshness, Made, MayRead, Origin, Table,
    add_code_mock, add_postman, apply as apply_made, code_hash, collection_operations, dataset_of,
    dataset_tables, free_mock_name, free_mock_port, freshness, from_source, from_spec, is_link,
    make, new_code_mock, source_path, stored_path, table, tree_operations, write as write_made,
};
pub use plan::{MockError, Plan};
pub use server::{
    Busy, EARLIER_MOCK_HEADER, Live, MOCK_HEADER, Options, PortChoice, SCENARIO_HEADER,
};
