//! Mock có dữ liệu: cặp `/x` và `/x/:id` có operation tạo thì thành một loại dữ liệu thêm, đọc, sửa, xóa
//! được; operation còn lại trả một câu cố định.

use s1post_spec::{ApiOperation, ApiReply};
use serde_json::{Map, Value, json};

use super::{Route, Script, fixed, guess, js, success};

const SEEDS: usize = 5;
const MOST_SEEDS: usize = 20;
/// Tên đã có nghĩa trong JavaScript hoặc trong file sinh ra.
const TAKEN: &[&str] = &[
    "arguments",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "console",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "http",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "module",
    "new",
    "null",
    "package",
    "pm",
    "private",
    "process",
    "protected",
    "public",
    "require",
    "rest",
    "return",
    "routes",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "exports",
];

/// Các đoạn của đường dẫn, đoạn thay đổi ghi thành `:`.
fn shape(path: &str) -> Vec<&str> {
    let segments = path.split('/').filter(|one| !one.is_empty());
    segments
        .map(|one| if one.starts_with(':') { ":" } else { one })
        .collect()
}

fn identifier(words: &[&str]) -> String {
    let mut name = String::new();
    for part in words
        .iter()
        .flat_map(|one| one.split(|c: char| !c.is_alphanumeric()))
    {
        let mut letters = part.chars();
        let Some(first) = letters.next() else {
            continue;
        };
        if name.is_empty() {
            name.extend(first.to_lowercase());
        } else {
            name.extend(first.to_uppercase());
        }
        name.push_str(letters.as_str());
    }
    if !name.starts_with(char::is_alphabetic) {
        name.insert_str(0, "data");
    }
    name
}

/// Tên chưa dùng, lấy thêm đoạn đứng trước khi trùng.
pub(super) fn free_name(taken: &mut Vec<String>, literals: &[&str]) -> String {
    let fits = |name: &str, taken: &[String]| {
        !TAKEN.contains(&name) && !taken.iter().any(|one| one == name)
    };
    let lengths = 1..=literals.len();
    let found = lengths
        .map(|length| identifier(&literals[literals.len() - length..]))
        .find(|name| fits(name, taken));
    let name = found.unwrap_or_else(|| {
        let base = identifier(literals);
        (2..)
            .map(|number| format!("{base}{number}"))
            .find(|name| fits(name, taken))
            .unwrap_or(base)
    });
    taken.push(name.clone());
    name
}

struct Group<'a> {
    /// Hình của `/x`.
    base: Vec<&'a str>,
    list: Option<&'a ApiOperation>,
    create: &'a ApiOperation,
    read: Option<&'a ApiOperation>,
    /// Operation đầu tiên trên `/x/:id`, cho tên của đoạn cuối.
    item: &'a ApiOperation,
}

fn is_of(base: &[&str], path: &str) -> bool {
    let shape = shape(path);
    shape.len() == base.len() + 1 && shape.starts_with(base) && shape.last() == Some(&":")
}

fn groups(operations: &[ApiOperation]) -> Vec<Group<'_>> {
    let mut all: Vec<Group<'_>> = vec![];
    for create in operations.iter().filter(|one| one.method == "POST") {
        let base = shape(&create.path);
        let holds_a_list = create
            .body
            .as_ref()
            .is_some_and(|body| body.get("type") == Some(&json!("array")));
        if base.last().is_none_or(|last| *last == ":")
            || holds_a_list
            || all.iter().any(|one| one.base == base)
        {
            continue;
        }
        let at = |method: &str, item: bool| {
            operations.iter().find(|one| {
                one.method == method
                    && if item {
                        is_of(&base, &one.path)
                    } else {
                        shape(&one.path) == base
                    }
            })
        };
        let item = operations.iter().find(|one| {
            matches!(one.method.as_str(), "GET" | "PUT" | "PATCH" | "DELETE")
                && is_of(&base, &one.path)
        });
        if let Some(item) = item {
            let (list, read) = (at("GET", false), at("GET", true));
            all.push(Group {
                base,
                list,
                create,
                read,
                item,
            });
        }
    }
    all
}

fn answer(operation: Option<&ApiOperation>) -> Option<&ApiReply> {
    let replies = &operation?.replies;
    let mut good = replies.iter().filter(|one| success(one.status));
    let first = good.next()?;
    Some(if first.is_example {
        first
    } else {
        good.find(|one| one.is_example).unwrap_or(first)
    })
}

/// Trường chứa mảng bản ghi khi danh sách được bọc trong một object.
fn list_field(sample: &Value) -> Option<String> {
    let fields = sample.as_object()?;
    let preferred = ["data", "items", "results", "records", "content"];
    let preferred = preferred
        .iter()
        .find(|name| fields.get(**name).is_some_and(Value::is_array));
    preferred.map(|name| (*name).to_owned()).or_else(|| {
        let mut arrays = fields.iter().filter(|(_, value)| value.is_array());
        arrays.next().map(|(name, _)| name.clone())
    })
}

/// Trường chứa bản ghi khi một bản ghi được bọc, như `{ data: { id } }`.
fn one_field(sample: &Value, id: &str) -> Option<String> {
    let fields = sample.as_object()?;
    if fields.contains_key(id) {
        return None;
    }
    let mut objects = fields.iter().filter(|(_, value)| value.get(id).is_some());
    let (name, _) = objects.next()?;
    objects.next().is_none().then(|| name.clone())
}

struct Records {
    list: Option<Value>,
    one: Option<String>,
    id: String,
    numeric: bool,
    seed: Vec<Value>,
    defaults: Map<String, Value>,
}

fn is_number(value: &Value) -> bool {
    value.is_number()
        || value
            .as_str()
            .is_some_and(|text| text.parse::<u64>().is_ok())
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Id {
    Number,
    /// Số viết thành chữ.
    Digits,
    Uuid,
}

/// Đặt id cho bản ghi thứ `index` khi nó chưa có.
pub(super) fn number_record(record: &mut Value, id: &str, kind: Id, index: usize) {
    let Some(fields) = record.as_object_mut() else {
        return;
    };
    if fields.contains_key(id) {
        return;
    }
    let number = index + 1;
    let value = match kind {
        Id::Number => json!(number),
        Id::Digits => json!(number.to_string()),
        Id::Uuid => json!(format!("00000000-0000-4000-8000-{number:012}")),
    };
    // Id đứng đầu cho dễ đọc.
    let rest = std::mem::take(fields);
    fields.insert(id.to_owned(), value);
    fields.extend(rest);
}

/// Schema có ràng buộc thì không bịa được id khác với giá trị mẫu.
fn is_fixed(schema: Option<&Value>) -> bool {
    let limits = ["enum", "const", "pattern", "minLength", "maxLength"];
    schema.is_some_and(|one| limits.iter().any(|key| one.get(key).is_some()))
}

fn records(group: &Group<'_>, key: &str, name: &str) -> Records {
    let listed = answer(group.list);
    let field = listed.and_then(|reply| list_field(&reply.sample));
    let items = listed.and_then(|reply| match &field {
        Some(field) => reply.sample.get(field),
        None => Some(&reply.sample),
    });
    let list = field.as_ref().map(|field| {
        let mut extra = listed.map_or(Value::Null, |reply| reply.sample.clone());
        if let Some(fields) = extra.as_object_mut() {
            fields.remove(field);
        }
        json!({ "field": field, "extra": extra })
    });
    let one_reply = answer(group.read).or_else(|| answer(Some(group.create)));
    let probe = |sample: &Value| one_field(sample, "id").or_else(|| one_field(sample, key));
    let one = one_reply.and_then(|reply| probe(&reply.sample));
    let single = one_reply.and_then(|reply| match &one {
        Some(one) => reply.sample.get(one),
        None => Some(&reply.sample),
    });
    let items = items
        .and_then(Value::as_array)
        .filter(|all| all.iter().all(Value::is_object));
    let template = items
        .and_then(|all| all.first())
        .or_else(|| single.filter(|one| one.is_object()));
    let listed_schema = listed
        .and_then(|reply| reply.schema.as_ref())
        .and_then(|schema| {
            let schema = match &field {
                Some(field) => guess::property(schema, field)?,
                None => schema,
            };
            guess::items(schema)
        });
    let schema = listed_schema.or_else(|| {
        let schema = one_reply.and_then(|reply| reply.schema.as_ref());
        match &one {
            Some(one) => schema.and_then(|schema| guess::property(schema, one)),
            None => schema.or(group.create.body.as_ref()),
        }
    });
    let id = match template {
        Some(record) if record.get("id").is_none() && record.get(key).is_some() => key,
        _ => "id",
    };
    let id_schema = schema.and_then(|schema| guess::property(schema, id));
    let format = id_schema.and_then(|one| one.get("format"));
    let is_text = id_schema.and_then(|one| one.get("type")) == Some(&json!("string"));
    let saved = template.and_then(|record| record.get(id));
    let kind = match saved {
        Some(value) if value.is_number() => Id::Number,
        _ if format == Some(&json!("uuid")) => Id::Uuid,
        Some(value) if is_number(value) => Id::Digits,
        Some(_) => Id::Uuid,
        None if is_text => Id::Digits,
        None => Id::Number,
    };

    let saved_list = listed.is_some_and(|reply| reply.is_example);
    let saved_one = one_reply.is_some_and(|reply| reply.is_example);
    let guessed = |index: usize| {
        let mut record = template.cloned().unwrap_or(Value::Null);
        guess::fill(&mut record, schema, "", name, index);
        if !is_fixed(id_schema)
            && let Some(fields) = record.as_object_mut()
        {
            fields.remove(id);
        }
        number_record(&mut record, id, kind, index);
        record
    };
    let generated = if is_fixed(id_schema) { 1 } else { SEEDS };
    let mut seed = match (items, single) {
        (Some(all), _) if saved_list && !all.is_empty() => {
            all.iter().take(MOST_SEEDS).cloned().collect()
        }
        (_, Some(one)) if saved_one && one.is_object() => vec![one.clone()],
        _ if template.is_some() => (0..generated).map(guessed).collect(),
        _ => vec![],
    };
    for (index, record) in seed.iter_mut().enumerate() {
        number_record(record, id, kind, index);
    }

    let sent = group.create.body.as_ref();
    let mut defaults = Map::new();
    if let (Some(sent), Some(Value::Object(fields))) = (sent, template) {
        let mut filled = Value::Object(fields.clone());
        guess::fill(&mut filled, schema, "", name, 0);
        if let Value::Object(filled) = filled {
            // Server tự đặt: trường client không gửi được, và trường câu trả lời luôn có mà client được bỏ.
            defaults = filled
                .into_iter()
                .filter(|(field, _)| {
                    let asked = guess::property(sent, field);
                    let is_server =
                        asked.is_none_or(|one| one.get("readOnly") == Some(&json!(true)));
                    let is_left_out =
                        schema.is_some_and(|one| requires(one, field)) && !requires(sent, field);
                    field != id && (is_server || is_left_out)
                })
                .collect();
        }
    }
    let numeric = kind != Id::Uuid;
    Records {
        list,
        one,
        id: id.to_owned(),
        numeric,
        seed,
        defaults,
    }
}

fn requires(schema: &Value, field: &str) -> bool {
    let own = schema.get("required").and_then(Value::as_array);
    own.is_some_and(|all| all.iter().any(|one| one == field))
        || schema
            .get("allOf")
            .and_then(Value::as_array)
            .is_some_and(|all| all.iter().any(|one| requires(one, field)))
}

/// Mã trả về khi body sai.
fn invalid(operation: &ApiOperation) -> u16 {
    let has = operation.replies.iter().any(|one| one.status == 422);
    if has { 422 } else { 400 }
}

struct Declared {
    name: String,
    /// Schema đã viết thành hằng, kèm tên hằng.
    schemas: Vec<(Value, String)>,
}

impl Declared {
    /// Tùy chọn của `create` và `update`.
    fn writing(
        &mut self,
        operation: &ApiOperation,
        suffix: &str,
        script: &mut Script,
        more: &str,
    ) -> String {
        let mut options = vec![];
        if let Some(body) = &operation.body {
            let known = self.schemas.iter().find(|(schema, _)| schema == body);
            let constant = match known {
                Some((_, constant)) => constant.clone(),
                None => {
                    let constant = format!("{}{suffix}", self.name);
                    script
                        .declarations
                        .push(format!("const {constant} = {};", js::literal(body, 0)));
                    self.schemas.push((body.clone(), constant.clone()));
                    constant
                }
            };
            options.push(format!("body: {constant}"));
        }
        if invalid(operation) != 400 {
            options.push(format!("invalid: {}", invalid(operation)));
        }
        if !more.is_empty() {
            options.push(more.to_owned());
        }
        if options.is_empty() {
            String::new()
        } else {
            format!("{{ {} }}", options.join(", "))
        }
    }
}

fn declaration(name: &str, key: &str, records: &Records) -> String {
    let mut lines = vec![format!(
        "const {name} = rest.resource({}, {{",
        js::text(name)
    )];
    let mut option = |label: &str, value: &Value| {
        lines.push(format!("  {label}: {},", js::literal(value, 2)));
    };
    if records.id != "id" {
        option("id", &json!(records.id));
    }
    if key != "id" {
        option("key", &json!(key));
    }
    if !records.numeric {
        option("numeric", &json!(false));
    }
    if let Some(list) = &records.list {
        option("list", list);
    }
    if let Some(one) = &records.one {
        option("one", &json!(one));
    }
    if !records.defaults.is_empty() {
        option("defaults", &Value::Object(records.defaults.clone()));
    }
    option("seed", &Value::Array(records.seed.clone()));
    lines.push("});".into());
    lines.join("\n")
}

pub(super) fn script(operations: &[ApiOperation]) -> Script {
    let mut script = Script::default();
    let mut taken = vec![];
    let groups = groups(operations);
    let mut declared: Vec<Option<Declared>> = groups.iter().map(|_| None).collect();
    for operation in operations {
        let method = operation.method.as_str();
        let found = groups.iter().position(|group| {
            (matches!(method, "GET" | "POST") && shape(&operation.path) == group.base)
                || (matches!(method, "GET" | "PUT" | "PATCH" | "DELETE")
                    && is_of(&group.base, &operation.path))
        });
        let Some(at) = found else {
            script.routes.push(Route::of(
                operation,
                operation.path.clone(),
                fixed(operation),
            ));
            continue;
        };
        let group = &groups[at];
        let key = group.item.path.rsplit('/').next().unwrap_or_default();
        let key = key.trim_start_matches(':');
        let base = group.create.path.trim_end_matches('/');
        let resource = declared[at].get_or_insert_with(|| {
            let literals: Vec<&str> = group
                .base
                .iter()
                .filter(|one| **one != ":")
                .copied()
                .collect();
            let name = free_name(&mut taken, &literals);
            let records = records(group, key, &name);
            script.declarations.push(declaration(&name, key, &records));
            Declared {
                name,
                schemas: vec![],
            }
        });
        let is_item = is_of(&group.base, &operation.path);
        let good = operation.replies.iter().find(|one| success(one.status));
        let status = |usual: u16| match good.map(|one| one.status) {
            Some(status) if status != usual => format!("status: {status}"),
            _ => String::new(),
        };
        let call = match (method, is_item) {
            ("GET", false) => "list()".to_owned(),
            ("GET", true) => "read()".to_owned(),
            ("POST", _) => format!(
                "create({})",
                resource.writing(operation, "Body", &mut script, &status(201))
            ),
            ("PUT", _) => format!(
                "update({})",
                resource.writing(operation, "Update", &mut script, "")
            ),
            ("PATCH", _) => format!(
                "update({})",
                resource.writing(operation, "Patch", &mut script, "partial: true")
            ),
            _ => {
                let more = status(204);
                if more.is_empty() {
                    "remove()".to_owned()
                } else {
                    format!("remove({{ {more} }})")
                }
            }
        };
        let path = if is_item {
            format!("{base}/:{key}")
        } else {
            base.to_owned()
        };
        let handler = format!("{}.{call}", resource.name);
        script.routes.push(Route::of(operation, path, handler));
    }
    script
}
