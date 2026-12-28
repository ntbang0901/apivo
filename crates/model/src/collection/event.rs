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
    /// The lines of `script.exec` joined with `\n`.
    pub source: String,
    pub disabled: bool,
    pub extra: Extra,
}

impl Event {
    /// `event` is usually an array, but some files write a single object. `None` for any other form.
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
        // A non-default type sits in `extra` and must win.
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

/// Some tools export arrays nested in arrays. Skipping the nesting would silently lose tests.
fn join_lines(exec: &Value) -> String {
    match exec {
        Value::Array(lines) => lines.iter().map(join_lines).collect::<Vec<_>>().join("\n"),
        other => scalar(other).unwrap_or_default(),
    }
}
