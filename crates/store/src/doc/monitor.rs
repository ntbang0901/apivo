use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{RunBodies, RunConfig, SendSettings};
use crate::compact;

/// Lịch chạy một collection, một folder hay vài request, nằm ở `monitors/<tên>.yaml`.
///
/// File chỉ nói chạy gì và khi nào. Có chạy trên một máy hay không thì máy đó tự giữ.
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
    /// ID của collection, folder hay request được chạy.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub targets: Vec<String>,
    /// ID của mọi request có mặt lúc người dùng chọn request hay xếp thứ tự. Request ngoài danh sách
    /// này không tự chạy. Trống là luôn chạy đúng những gì collection đang có.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub known: Vec<String>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub schedule: Schedule,
    #[serde(serialize_with = "write_run", deserialize_with = "read_run")]
    pub run: RunConfig,
    /// Cách gửi riêng của monitor, đè lên cài đặt chung của app. Cài đặt của request vẫn thắng.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub send: SendSettings,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub alert: AlertDoc,
    /// Như `RequestDoc::extra`.
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

/// Khi nào thì chạy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Schedule {
    /// Năm ô kiểu cron. Trống là chỉ chạy khi được gọi.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub cron: String,
    /// Tên múi giờ như `Asia/Ho_Chi_Minh`. Trống là múi giờ của máy.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub timezone: String,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub missed: Missed,
}

/// Làm gì với những lượt đã lỡ vì máy tắt, ngủ hay app đóng.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Missed {
    /// Chạy bù đúng một lần.
    #[default]
    Once,
    /// Bỏ, chờ lượt sau.
    Skip,
}

/// Báo cho ai khi monitor hỏng.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct AlertDoc {
    /// Thông báo của hệ điều hành.
    #[serde(skip_serializing_if = "compact::on")]
    pub system: bool,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub to: Vec<String>,
    /// Báo sau bao nhiêu lượt hỏng liền nhau.
    pub after: u32,
    /// Nhiều nhất bao nhiêu lần cho một đợt hỏng.
    pub most: u32,
    #[serde(skip_serializing_if = "compact::on")]
    pub recovered: bool,
    /// Báo trước khi chứng chỉ hết hạn bao nhiêu ngày.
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

/// Monitor mặc định không giữ biến script đổi và chỉ giữ body của request hỏng, ngược với một lượt
/// chạy bằng tay. Hai mục này luôn được ghi ra để file nói rõ, và để `RunConfig` đọc ở nơi khác vẫn
/// ra đúng giá trị.
fn write_run<S: Serializer>(run: &RunConfig, to: S) -> Result<S::Ok, S::Error> {
    let mut value = serde_json::to_value(run).map_err(ser::Error::custom)?;
    if let Value::Object(map) = &mut value {
        // Monitor đã có tên riêng.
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
