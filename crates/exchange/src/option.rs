use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

/// Một lựa chọn để giao diện vẽ ra mà không cần biết nó dùng làm gì. Tên hiện cho người dùng do giao
/// diện đặt theo `id`, vì giao diện có nhiều ngôn ngữ.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct OptionSpec {
    pub id: &'static str,
    #[serde(flatten)]
    #[ts(flatten)]
    pub kind: OptionKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum OptionKind {
    Toggle {
        default: bool,
    },
    Number {
        default: u32,
        max: u32,
    },
    Choice {
        default: &'static str,
        values: &'static [&'static str],
    },
    Text {
        default: &'static str,
    },
}

/// Giá trị người dùng đã chọn. Thiếu hoặc sai thì dùng giá trị mặc định.
#[derive(Clone, Copy, Debug)]
pub struct Chosen<'a> {
    specs: &'a [OptionSpec],
    values: &'a Map<String, Value>,
}

impl<'a> Chosen<'a> {
    pub fn new(specs: &'a [OptionSpec], values: &'a Map<String, Value>) -> Self {
        Self { specs, values }
    }

    pub fn toggle(&self, id: &str) -> bool {
        match self.kind(id) {
            OptionKind::Toggle { default } => self.value(id).as_bool().unwrap_or(default),
            _ => mismatch(id),
        }
    }

    pub fn number(&self, id: &str) -> u32 {
        match self.kind(id) {
            OptionKind::Number { default, max } => self
                .value(id)
                .as_u64()
                .and_then(|value| value.try_into().ok())
                .filter(|value| *value <= max)
                .unwrap_or(default),
            _ => mismatch(id),
        }
    }

    pub fn choice(&self, id: &str) -> &'static str {
        match self.kind(id) {
            OptionKind::Choice { default, values } => self
                .value(id)
                .as_str()
                .and_then(|value| values.iter().find(|one| **one == value))
                .unwrap_or(&default),
            _ => mismatch(id),
        }
    }

    pub fn text(&self, id: &str) -> &'a str {
        match self.kind(id) {
            OptionKind::Text { default } => self.value(id).as_str().unwrap_or(default),
            _ => mismatch(id),
        }
    }

    fn kind(&self, id: &str) -> OptionKind {
        let spec = self.specs.iter().find(|spec| spec.id == id);
        spec.unwrap_or_else(|| mismatch(id)).kind
    }

    fn value(&self, id: &str) -> &'a Value {
        self.values.get(id).unwrap_or(&Value::Null)
    }
}

fn mismatch(id: &str) -> ! {
    panic!("lựa chọn {id} chưa được khai báo đúng kiểu")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SPECS: &[OptionSpec] = &[
        OptionSpec {
            id: "trim",
            kind: OptionKind::Toggle { default: true },
        },
        OptionSpec {
            id: "indent",
            kind: OptionKind::Number { default: 2, max: 8 },
        },
        OptionSpec {
            id: "quote",
            kind: OptionKind::Choice {
                default: "single",
                values: &["single", "double"],
            },
        },
    ];

    fn read(values: Value) -> (bool, u32, &'static str) {
        let Value::Object(values) = values else {
            panic!("phải là object")
        };
        let chosen = Chosen::new(SPECS, &values);
        (
            chosen.toggle("trim"),
            chosen.number("indent"),
            chosen.choice("quote"),
        )
    }

    #[test]
    fn what_the_user_chose_is_used() {
        assert_eq!(
            read(json!({ "trim": false, "indent": 4, "quote": "double" })),
            (false, 4, "double")
        );
    }

    #[test]
    fn missing_or_wrong_choices_fall_back_to_the_default() {
        assert_eq!(read(json!({})), (true, 2, "single"));
        assert_eq!(
            read(json!({ "trim": "yes", "indent": 99, "quote": "none" })),
            (true, 2, "single")
        );
    }

    #[test]
    fn the_interface_receives_everything_it_needs_to_draw_a_field() {
        assert_eq!(
            serde_json::to_value(SPECS[2]).unwrap(),
            json!({
                "id": "quote",
                "type": "choice",
                "default": "single",
                "values": ["single", "double"],
            })
        );
    }
}
