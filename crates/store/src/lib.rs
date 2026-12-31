//! The user's data: the shape of each item and how items are stored as files.
//!
//! Every request, folder, collection, environment and mock is a YAML file a person can read. This
//! crate knows nothing about the network or the interface, and is the only place that writes into
//! the user's folder.

mod compact;
mod convert;
mod diff;
mod doc;
mod file;
mod find;
mod lint;
mod merge;
mod pick;
mod spots;
mod tree;
mod workspace;

pub use convert::{
    CheckNote, check_reported, check_script, collection_from_model, collection_to_model,
    describe_check, environment_from_scope, scope_from_environment, settings_to_model,
    split_checks, split_events,
};
pub use diff::{PartChange, PartChangeKind, diff};
pub use doc::{
    AlertDoc, AuthDoc, BodyDoc, BodyKind, CheckDoc, CollectionDoc, CollectionSpec, ColumnKind,
    Common, CommonMut, CompareRules, CsvOptions, DatasetDoc, Doc, EnvironmentDoc, ExampleDoc,
    ExampleRequest, ExampleResponse, FaultEnd, Field, FolderDoc, GroupGrpc, GrpcDefinition,
    GrpcDoc, GrpcMessage, GrpcOptions, HeaderPreset, HttpChoice, JsonOptions, Kind, LinkDoc,
    LinkPart, MOCK_PORT, Missed, MockAddress, MockAnswers, MockDoc, MockFaults, MockFrom,
    MockHelper, MockMatch, MockMode, MockScenario, MockSourceKind, MonitorDoc, PartDoc, PartKind,
    PayloadKind, ProxyChoice, ReadOptions, RequestDoc, RequestSpec, RunBeyond, RunBodies,
    RunConfig, RunCookies, RunMock, RunRows, RunStop, SPEC_KEY, SavedBody, SavedMessage, Schedule,
    Scripts, SendSettings, SocketConnection, SocketMessage, SourceDoc, SourceKind, UNKNOWN_MARK,
    UrlRules, VariableDoc, ViewDoc, WebSocketDoc, picked_by_tags,
};
pub use file::{Parsed, file_text, file_text_after, kind_of, parse_file};
pub use find::SplitKey;
pub use lint::{Finding, FindingCode, Fix, apply_fix, lint, lint_text};
pub use merge::{Merged, merge, merge_content, merge_lines};
pub use pick::{Picked, passed_over, picks};
pub use spots::{Spot, Step, choose};
pub use tree::{Tree, id_from, new_id};
pub use workspace::{
    Change, Content, EARLIER_MANIFEST, EARLIER_SHARED_FILE, Entry, GLOBALS, MANIFEST, MONITOR_KIND,
    MONITORS, Manifest, MonitorEntry, Place, Placed, Problem, Raw, Removed, SHARED_DIRS,
    SHARED_FILE, Save, StoreError, Workspace, as_yaml, carries_only_its_files, carry_mock_files,
    content_from_yaml, content_of, content_yaml, dataset_file, is_manifest_path, is_mock_helper,
    is_mock_scenario, is_portable, is_shared_path, manifest_in, mock_files_at_run, parse_monitor,
    read_monitors, settle_files, shared_file_in, shared_mock_files, write_atomically,
    write_dataset_file,
};
