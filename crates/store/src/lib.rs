//! Dữ liệu của người dùng: hình dạng của từng phần tử và cách lưu chúng thành file.
//!
//! Mỗi request, folder, collection, environment và mock là một file YAML đọc được bằng mắt. Crate này
//! không biết gì về mạng hay giao diện, và là nơi duy nhất ghi vào thư mục của người dùng.

mod compact;
mod convert;
mod diff;
mod doc;
mod file;
mod find;
mod lint;
mod merge;
mod pick;
mod tree;
mod workspace;

pub use convert::{
    CheckNote, check_reported, check_script, collection_from_model, collection_to_model,
    describe_check, environment_from_scope, scope_from_environment, settings_to_model,
    split_checks, split_events,
};
pub use diff::{PartChange, PartChangeKind, diff};
pub use doc::{
    AuthDoc, BodyDoc, BodyKind, CheckDoc, CollectionDoc, Common, CommonMut, CompareRules, Doc,
    EnvironmentDoc, ExampleDoc, ExampleRequest, ExampleResponse, FaultEnd, Field, FolderDoc,
    HttpChoice, Kind, LinkDoc, LinkPart, MOCK_PORT, MockAddress, MockAnswers, MockDoc, MockFaults,
    MockFrom, MockHelper, MockMatch, MockMode, MockScenario, MockSourceKind, PartDoc, PartKind,
    PayloadKind, RequestDoc, RunBodies, RunConfig, RunCookies, RunMock, RunStop, SavedBody,
    SavedMessage, Scripts, SendSettings, SocketConnection, SocketMessage, VariableDoc,
    WebSocketDoc, picked_by_tags,
};
pub use file::{Parsed, file_text, kind_of, parse_file};
pub use find::SplitKey;
pub use lint::{Finding, FindingCode, Fix, apply_fix, lint, lint_text};
pub use merge::{Merged, merge};
pub use pick::{Picked, passed_over, picks};
pub use tree::{Tree, id_from, new_id};
pub use workspace::{
    Change, Entry, GLOBALS, Manifest, Place, Placed, Problem, Removed, Save, StoreError, Workspace,
    as_yaml, is_portable, write_atomically,
};
