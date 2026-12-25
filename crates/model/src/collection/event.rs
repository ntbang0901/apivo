use serde_json::{Map, Value, json};

use crate::{
    Extra,
    json::{keep_rest, merge, scalar, truthy},
};

const SCRIPT_TYPE: &str = "text/javascript";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listen {
    PreRequest,
    Test,
    Other(String),
}

impl Listen {
    fn from_name(name: &str) -> Self {
        match name {
            "prerequest" => Self::PreRequest,
            "test" => Self::Test,
            other => Self::Other(other.to_owned()),
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::PreRequest => "prerequest",
            Self::Test => "test",
            Self::Other(name) => name,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub listen: Listen,
    /// Các dòng của `script.exec` nối bằng `\n`.
    pub source: String,
    pub disabled: bool,
    pub extra: Extra,
}

impl Event {
    /// `event` thường là mảng, nhưng có file ghi thẳng một object. `None` khi là dạng khác.
    pub(crate) fn list(value: &Value) -> Option<Vec<Self>> {
        match value {
            Value::Null => Some(vec![]),
            Value::Array(items) => Some(
                items
                    .iter()
                    .filter_map(Value::as_object)
                    .map(Self::from_map)
                    .collect(),
            ),
            Value::Object(map) if map.contains_key("listen") => Some(vec![Self::from_map(map)]),
            _ => None,
        }
    }

    fn from_map(map: &Map<String, Value>) -> Self {
        let mut event = Self {
            listen: Listen::Other(String::new()),
            source: String::new(),
            disabled: false,
            extra: Extra::new(),
        };
        for (key, value) in map {
            match key.as_str() {
                "listen" => event.listen = Listen::from_name(&scalar(value).unwrap_or_default()),
                "disabled" => event.disabled = truthy(value),
                "script" => event.read_script(value),
                _ => {
                    event.extra.insert(key.clone(), value.clone());
                }
            }
        }
        event
    }

    fn read_script(&mut self, script: &Value) {
        let Value::Object(map) = script else {
            self.source = join_lines(script);
            return;
        };
        let mut rest = map.clone();
        if let Some(exec) = rest.shift_remove("exec") {
            self.source = join_lines(&exec);
        }
        if rest.get("type").is_some_and(|kind| kind == SCRIPT_TYPE) {
            rest.shift_remove("type");
        }
        keep_rest(&mut self.extra, "script", rest);
    }

    pub(crate) fn to_value(&self) -> Value {
        let mut script = Map::new();
        // Kiểu khác mặc định nằm trong `extra` và phải thắng.
        let kind = self
            .extra
            .get("script")
            .and_then(|script| script.get("type"));
        script.insert(
            "type".into(),
            kind.cloned().unwrap_or_else(|| SCRIPT_TYPE.into()),
        );
        script.insert("exec".into(), self.source.split('\n').collect());
        let mut map = Map::new();
        map.insert("listen".into(), self.listen.name().into());
        map.insert("script".into(), script.into());
        if self.disabled {
            map.insert("disabled".into(), json!(true));
        }
        merge(&mut map, &self.extra);
        Value::Object(map)
    }
}

fn join_lines(exec: &Value) -> String {
    match exec {
        Value::Array(lines) => {
            let lines: Vec<_> = lines
                .iter()
                .map(|line| scalar(line).unwrap_or_default())
                .collect();
            lines.join("\n")
        }
        other => scalar(other).unwrap_or_default(),
    }
}
