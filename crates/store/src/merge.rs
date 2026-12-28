//! Ghép hai bản sửa khác nhau của cùng một phần tử.

use std::{borrow::Cow, collections::HashSet};

use serde_json::{Map, Value};

use crate::{Content, DatasetDoc, Doc, LinkPart, doc::same_check};

#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    /// Đã gồm mọi thay đổi không đụng nhau. Chỗ đụng nhau thì giữ bản `mine`.
    pub doc: Doc,
    /// Những phần cả hai bên cùng sửa mà khác nhau, ví dụ `url` hay `headers`.
    pub conflicts: Vec<String>,
}

/// `base` là bản mà cả hai bên cùng bắt đầu sửa.
pub fn merge(base: &Doc, mine: &Doc, theirs: &Doc) -> Result<Merged, serde_json::Error> {
    // Hai loại có những trường khác nhau, trộn vào nhau thì chữ của một bên rơi vào chỗ không ai đọc.
    if theirs.kind() != mine.kind() {
        let (doc, conflicts) = if mine == base {
            (theirs, vec![])
        } else if theirs == base {
            (mine, vec![])
        } else {
            (mine, vec!["kind".to_owned()])
        };
        return Ok(Merged {
            doc: doc.clone(),
            conflicts,
        });
    }
    let theirs = &*without_replaced_parts(base, mine, theirs);
    let read = |doc: &Doc| match serde_json::to_value(doc)? {
        Value::Object(map) => Ok(map),
        _ => Ok::<_, serde_json::Error>(Map::new()),
    };
    let sides = (read(base)?, read(mine)?, read(theirs)?);
    let mut conflicts = vec![];
    let doc = objects(&sides.0, &sides.1, &sides.2, &mut |key| {
        conflicts.push(key.to_owned());
    });
    Ok(Merged {
        doc: serde_json::from_value(Value::Object(doc))?,
        conflicts,
    })
}

/// Như [`merge`], nhưng chữ nhiều dòng (body, script, mô tả) mà hai bên sửa hai dòng khác nhau thì
/// ghép theo dòng trước.
pub fn merge_lines(base: &Doc, mine: &Doc, theirs: &Doc) -> Result<Merged, serde_json::Error> {
    if mine.kind() != theirs.kind() || base.kind() != mine.kind() {
        return merge(base, mine, theirs);
    }
    let read = serde_json::to_value::<&Doc>;
    let (mut left, mut right) = (read(mine)?, read(theirs)?);
    join_lines(&read(base)?, &mut left, &mut right);
    let (left, right) = (
        serde_json::from_value(left)?,
        serde_json::from_value(right)?,
    );
    merge(base, &left, &right)
}

/// [`merge_lines`] trên nội dung đúng như trong file, để khóa lạ ở mọi cấp không mất khi ghép. Không
/// có bản nền thì coi bản nền là một phần tử trống: chỗ nào hai bên ghi khác nhau thì hỏi.
pub fn merge_content(
    base: Option<&Content>,
    mine: &Content,
    theirs: &Content,
) -> (Content, Vec<String>) {
    // Hai loại có những trường khác nhau, trộn vào nhau thì chữ của một bên rơi vào chỗ không ai đọc.
    if mine.get("kind") != theirs.get("kind") {
        return if base == Some(mine) {
            (theirs.clone(), vec![])
        } else if base == Some(theirs) {
            (mine.clone(), vec![])
        } else {
            (mine.clone(), vec!["kind".to_owned()])
        };
    }
    let blank;
    let base = match base {
        Some(base) => base,
        None => {
            blank = mine
                .get("kind")
                .map(|kind| ("kind".to_owned(), kind.clone()))
                .into_iter()
                .collect();
            &blank
        }
    };
    // Mỗi máy lưu mẫu header đầu tiên của mình thì giữ cả hai, không phải chọn một danh sách.
    let mut base = Cow::Borrowed(base);
    let presets = "headerPresets";
    if mine.get("kind").and_then(Value::as_str) == Some("workspace")
        && !base.contains_key(presets)
        && (mine.contains_key(presets) && theirs.contains_key(presets))
    {
        base.to_mut().insert(presets.into(), Value::Array(vec![]));
    }
    let base = base.as_ref();
    let mut left = Value::Object(mine.clone());
    let mut right = Value::Object(theirs.clone());
    if base.get("kind") == mine.get("kind") {
        join_lines(&Value::Object(base.clone()), &mut left, &mut right);
    }
    let (Value::Object(left), Value::Object(right)) = (left, right) else {
        return (mine.clone(), vec![]);
    };
    let mut conflicts = vec![];
    let merged = objects(base, &left, &right, &mut |key| {
        conflicts.push(key.to_owned())
    });
    // Mỗi bên thêm một view cùng tên thì ghép từng dòng ra một dataset không ghi được.
    if conflicts.is_empty() && names_clash(&merged) {
        return (mine.clone(), vec!["views".to_owned()]);
    }
    (merged, conflicts)
}

fn names_clash(content: &Content) -> bool {
    if content.get("kind").and_then(Value::as_str) != Some("dataset") {
        return false;
    }
    serde_json::from_value::<DatasetDoc>(Value::Object(content.clone()))
        .is_ok_and(|doc| doc.name_clash().is_some())
}

fn join_lines(base: &Value, mine: &mut Value, theirs: &mut Value) {
    match (base, mine, theirs) {
        (Value::Object(base), Value::Object(mine), Value::Object(theirs)) => {
            for (key, base) in base {
                if let (Some(mine), Some(theirs)) = (mine.get_mut(key), theirs.get_mut(key)) {
                    join_lines(base, mine, theirs);
                }
            }
        }
        (Value::String(base), Value::String(mine), Value::String(theirs))
            if base.contains('\n') && mine != theirs && base != mine && base != theirs =>
        {
            let merge =
                similar::TextMerge::from_lines(base.as_str(), mine.as_str(), theirs.as_str());
            if !merge.is_conflicted() {
                let whole = merge.to_string();
                drop(merge);
                mine.clone_from(&whole);
                *theirs = whole;
            }
        }
        _ => {}
    }
}

/// Phần của bản liên kết vừa được viết riêng ở `mine` thì thôi theo bản gốc. Bản gốc đổi phần đó thế
/// nào cũng không phải là hai bên cùng sửa.
fn without_replaced_parts<'a>(base: &Doc, mine: &Doc, theirs: &'a Doc) -> Cow<'a, Doc> {
    let (Doc::Request(base), Doc::Request(mine), Doc::Request(file)) = (base, mine, theirs) else {
        return Cow::Borrowed(theirs);
    };
    if [base, mine, file].iter().any(|doc| doc.link.is_none()) {
        return Cow::Borrowed(theirs);
    }
    let mut file = file.clone();
    for part in LinkPart::ALL {
        let is_replaced = mine.writes(*part) && !base.writes(*part) && !file.writes(*part);
        if is_replaced {
            part.copy(base, &mut file);
        }
    }
    Cow::Owned(Doc::Request(file))
}

/// Hai bên sửa cùng một chỗ theo hai cách khác nhau.
pub(crate) struct Clash;

/// `None` là chỗ này không có gì, hoặc đã bị xóa.
pub(crate) type Side<'a> = Option<&'a Value>;

fn values(base: Side, mine: Side, theirs: Side) -> Result<Option<Value>, Clash> {
    if mine == theirs || theirs == base {
        return Ok(mine.cloned());
    }
    if mine == base {
        return Ok(theirs.cloned());
    }
    match (base, mine, theirs) {
        (Some(Value::Object(base)), Some(Value::Object(mine)), Some(Value::Object(theirs))) => {
            // Body và xác thực: mỗi kiểu dùng những trường khác nhau, trộn hai kiểu thì không ra gì.
            if base.get("type") != mine.get("type") || base.get("type") != theirs.get("type") {
                return Err(Clash);
            }
            let mut clashed = false;
            let merged = objects(base, mine, theirs, &mut |_| clashed = true);
            if clashed {
                Err(Clash)
            } else {
                Ok(Some(Value::Object(merged)))
            }
        }
        (Some(Value::Array(base)), Some(Value::Array(mine)), Some(Value::Array(theirs))) => {
            lists(base, mine, theirs).map(|list| Some(Value::Array(list)))
        }
        _ => Err(Clash),
    }
}

fn objects(
    base: &Map<String, Value>,
    mine: &Map<String, Value>,
    theirs: &Map<String, Value>,
    clash: &mut dyn FnMut(&str),
) -> Map<String, Value> {
    let added = theirs.keys().filter(|key| !mine.contains_key(*key));
    let mut merged = Map::new();
    for key in mine.keys().chain(added) {
        let value = values(base.get(key), mine.get(key), theirs.get(key)).unwrap_or_else(|_| {
            clash(key);
            mine.get(key).cloned()
        });
        if let Some(value) = value {
            merged.insert(key.clone(), value);
        }
    }
    merged
}

/// Ghép theo ID hoặc tên của từng dòng, nên hai bên sửa hai header khác nhau thì không đụng nhau.
fn lists(base: &[Value], mine: &[Value], theirs: &[Value]) -> Result<Vec<Value>, Clash> {
    let (base, mine, theirs) = (Rows::of(base)?, Rows::of(mine)?, Rows::of(theirs)?);
    // Cả hai cùng đổi tên một dòng thì trông như cùng xóa nó rồi mỗi bên thêm một dòng khác.
    let both_dropped = (base.names.iter()).any(|name| !mine.has(name) && !theirs.has(name));
    if both_dropped && mine.adds_to(&base) && theirs.adds_to(&base) {
        return Err(Clash);
    }
    let shared = |rows: &Rows| -> Vec<String> {
        let everywhere = |name: &&String| base.has(name) && mine.has(name) && theirs.has(name);
        rows.names.iter().filter(everywhere).cloned().collect()
    };
    let (first, second) = if shared(&mine) == shared(&base) {
        (&theirs, &mine)
    } else if shared(&theirs) == shared(&base) || shared(&mine) == shared(&theirs) {
        (&mine, &theirs)
    } else {
        return Err(Clash);
    };
    let mut merged = vec![];
    for name in woven(first, second) {
        merged.extend(values(base.get(&name), mine.get(&name), theirs.get(&name))?);
    }
    Ok(merged)
}

/// Thứ tự của `first`, dòng chỉ có ở `second` thì đứng ngay sau dòng nó vẫn đứng sau.
pub(crate) fn woven(first: &Rows, second: &Rows) -> Vec<String> {
    let mut names = first.names.clone();
    let mut at = 0;
    for name in &second.names {
        at = match names.iter().position(|known| known == name) {
            Some(place) => place + 1,
            None => {
                names.insert(at, name.clone());
                at + 1
            }
        };
    }
    names
}

pub(crate) struct Rows<'a> {
    rows: &'a [Value],
    names: Vec<String>,
}

impl<'a> Rows<'a> {
    /// Có dòng trùng tên thì không biết dòng nào ứng với dòng nào.
    pub(crate) fn of(rows: &'a [Value]) -> Result<Self, Clash> {
        let name = |row: &Value| match row {
            Value::String(text) => Some(text.clone()),
            // Ví dụ có ID, nên bên này đổi tên còn bên kia sửa nội dung vẫn là cùng một ví dụ.
            Value::Object(row) => same_check(row).or_else(|| {
                let id = row.get("id").filter(|id| **id != "");
                id.or(row.get("name"))?.as_str().map(str::to_owned)
            }),
            _ => None,
        };
        let names: Vec<String> = rows.iter().map(name).collect::<Option<_>>().ok_or(Clash)?;
        let distinct: HashSet<&String> = names.iter().collect();
        if distinct.len() < names.len() {
            return Err(Clash);
        }
        Ok(Self { rows, names })
    }

    fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub(crate) fn get(&self, name: &str) -> Side<'a> {
        let at = self.names.iter().position(|known| known == name)?;
        self.rows.get(at)
    }

    /// Tên những dòng mà `other` cũng có, theo thứ tự ở đây.
    pub(crate) fn shared_with(&self, other: &Self) -> Vec<&str> {
        let names = self.names.iter().map(String::as_str);
        names.filter(|name| other.has(name)).collect()
    }

    fn adds_to(&self, base: &Self) -> bool {
        self.names.iter().any(|name| !base.has(name))
    }
}
