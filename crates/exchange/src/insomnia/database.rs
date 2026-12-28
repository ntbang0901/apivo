//! The app's data folder: one file per kind, one JSON per line, later lines replacing earlier ones.

use serde_json::{Map, Value};

use crate::{Beside, Bundle, foreign::field_of, text::decode};

/// The file standing for the whole folder.
pub(crate) const WORKSPACES: &str = "insomnia.Workspace.db";

const FILES: [(&str, &str); 7] = [
    ("insomnia.RequestGroup.db", "request_group"),
    ("insomnia.Request.db", "request"),
    ("insomnia.Environment.db", "environment"),
    ("insomnia.CookieJar.db", "cookie_jar"),
    ("insomnia.GrpcRequest.db", "grpc_request"),
    ("insomnia.WebSocketRequest.db", "websocket_request"),
    ("insomnia.WebSocketPayload.db", "websocket_payload"),
];

pub(super) fn resources(workspaces: &[u8], beside: &dyn Beside, bundle: &mut Bundle) -> Vec<Value> {
    let mut found = records(workspaces, "workspace", "Workspace", bundle);
    for (file, kind) in FILES {
        if let Ok(bytes) = beside.read(file) {
            let name = file.trim_start_matches("insomnia.").trim_end_matches(".db");
            found.extend(records(&bytes, kind, name, bundle));
        }
    }
    found
}

fn records(bytes: &[u8], kind: &str, table: &str, bundle: &mut Bundle) -> Vec<Value> {
    let mut latest: Map<String, Value> = Map::new();
    let mut broken = 0;
    for line in decode(bytes).lines().filter(|line| !line.trim().is_empty()) {
        let Ok(Value::Object(mut record)) = serde_json::from_str(line) else {
            broken += 1;
            continue;
        };
        let Some(Value::String(id)) = record.get("_id") else {
            continue;
        };
        let id = id.clone();
        if record.get("$$deleted") == Some(&Value::Bool(true)) {
            latest.shift_remove(&id);
        } else {
            record.insert("_type".into(), kind.into());
            latest.insert(id, record.into());
        }
    }
    if broken > 0 {
        let file = format!("insomnia.{table}.db");
        bundle.note("", format!("broken lines in {file} were skipped: {broken}"));
    }
    latest
        .into_iter()
        .map(|(_, record)| record)
        .filter(|record| !field_of(record, "_id").is_empty())
        .collect()
}
