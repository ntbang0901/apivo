use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{RunBodies, RunConfig, SendSettings};
use crate::compact;

/// The schedule for running a collection, a folder or a few requests, in `monitors/<name>.yaml`.
///
/// The file only says what to run and when. Whether it runs on a given machine is that machine's
/// own choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MonitorDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub description: String,
    /// ID of the collection, folder or request to run.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub targets: Vec<String>,
    /// IDs of every request present when the user picked requests or ordered them. Requests outside
    /// this list do not run on their own. Empty always runs exactly what the collection has.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub known: Vec<String>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub schedule: Schedule,
    #[serde(serialize_with = "write_run", deserialize_with = "read_run")]
    pub run: RunConfig,
    /// Send settings of the monitor, overriding the app's general settings. Request settings still
    /// win.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub send: SendSettings,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub alert: AlertDoc,
    /// Like `RequestDoc::extra`.
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

/// When to run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Schedule {
    /// Five cron-style fields. Empty runs only when called.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub cron: String,
    /// Time zone name like `Asia/Ho_Chi_Minh`. Empty means the machine's time zone.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub timezone: String,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub missed: Missed,
}

/// What to do with runs missed because the machine was off, asleep or the app closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Missed {
    /// Run once to catch up.
    #[default]
    Once,
    /// Skip and wait for the next run.
    Skip,
}

/// Who to tell when the monitor fails.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct AlertDoc {
    /// An operating system notification.
    #[serde(skip_serializing_if = "compact::on")]
    pub system: bool,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub to: Vec<String>,
    /// Notify after how many failed runs in a row.
    pub after: u32,
    /// How many times at most per failure streak.
    pub most: u32,
    #[serde(skip_serializing_if = "compact::on")]
    pub recovered: bool,
    /// Notify how many days before a certificate expires.
    pub certificate_days: u32,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl Default for AlertDoc {
    fn default() -> Self {
        Self {
            system: true,
            to: vec![],
            after: 1,
            most: 3,
            recovered: true,
            certificate_days: 14,
            extra: Map::new(),
        }
    }
}

/// By default a monitor keeps no variables changed by scripts and keeps only the bodies of failed
/// requests, the opposite of a manual run. Both are always written out so the file says it plainly,
/// and so `RunConfig` read elsewhere still gets the right values.
fn write_run<S: Serializer>(run: &RunConfig, to: S) -> Result<S::Ok, S::Error> {
    let mut value = serde_json::to_value(run).map_err(ser::Error::custom)?;
    if let Value::Object(map) = &mut value {
        // A monitor already has its own name.
        if run.name.is_empty() {
            map.shift_remove("name");
        }
        map.insert("keepVariables".into(), run.keep_variables.into());
        let bodies = serde_json::to_value(run.bodies).map_err(ser::Error::custom)?;
        map.insert("bodies".into(), bodies);
    }
    value.serialize(to)
}

fn read_run<'de, D: Deserializer<'de>>(source: D) -> Result<RunConfig, D::Error> {
    let given = Option::<Map<String, Value>>::deserialize(source)?.unwrap_or_default();
    let has_keep = given.contains_key("keepVariables");
    let has_bodies = given.contains_key("bodies");
    let mut run: RunConfig =
        serde_json::from_value(Value::Object(given)).map_err(de::Error::custom)?;
    if !has_keep {
        run.keep_variables = false;
    }
    if !has_bodies {
        run.bodies = RunBodies::Failed;
    }
    Ok(run)
}

impl Default for MonitorDoc {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            targets: vec![],
            known: vec![],
            schedule: Schedule::default(),
            run: RunConfig {
                keep_variables: false,
                bodies: RunBodies::Failed,
                ..RunConfig::default()
            },
            send: SendSettings::default(),
            alert: AlertDoc::default(),
            extra: Map::new(),
        }
    }
}
