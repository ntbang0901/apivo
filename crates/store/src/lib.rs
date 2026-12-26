//! Dữ liệu của người dùng: hình dạng của từng phần tử và cách lưu chúng thành file.
//!
//! Mỗi request, folder, collection, environment và mock là một file YAML đọc được bằng mắt. Crate này
//! không biết gì về mạng hay giao diện, và là nơi duy nhất ghi vào thư mục của người dùng.

mod compact;
mod convert;
mod doc;
mod merge;
mod pick;
mod tree;
mod workspace;

pub use convert::{
    collection_from_model, collection_to_model, environment_from_scope, scope_from_environment,
    settings_to_model,
};
pub use doc::{
    AuthDoc, BodyDoc, BodyKind, CollectionDoc, CompareRules, Doc, EnvironmentDoc, ExampleDoc,
    ExampleRequest, ExampleResponse, FaultEnd, Field, FolderDoc, HttpChoice, Kind, LinkDoc,
    LinkPart, MOCK_PORT, MockAddress, MockDoc, MockFaults, MockMatch, MockScenario, PartDoc,
    PartKind, RequestDoc, RunBodies, RunConfig, RunCookies, RunMock, RunStop, SavedBody, Scripts,
    SendSettings, VariableDoc, picked_by_tags,
};
pub use merge::{Merged, merge};
pub use pick::{Picked, picks};
pub use tree::{Tree, id_from, new_id};
pub use workspace::{
    Change, Entry, GLOBALS, Manifest, Place, Placed, Problem, Removed, Save, StoreError, Workspace,
    as_yaml,
};
