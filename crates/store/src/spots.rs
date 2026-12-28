//! Từng chỗ khác nhau giữa hai bản của một phần tử, để người dùng chọn riêng mỗi chỗ.

use serde_json::{Map, Value};

use crate::{
    Content,
    merge::{Rows, Side, woven},
};

/// Những phần mà các trường con chỉ có nghĩa khi đi cùng nhau: tên của người này với mật khẩu của
/// người kia thì không đăng nhập được.
const WHOLE: [&str; 9] = [
    "kind",
    "auth",
    "link",
    "schedule",
    "definition",
    "grpc",
    "from",
    "address",
    "match",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Key(String),
    /// Một dòng của danh sách, theo ID hay tên của nó.
    Row(String),
}

/// Đường tới một chỗ khác nhau. Chọn bản nào cho chỗ đó thì những chỗ khác không đổi theo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot(pub Vec<Step>);

impl Spot {
    /// Dạng chữ, riêng cho từng chỗ trong một phần tử.
    pub fn key(&self) -> String {
        let mut whole = String::new();
        for step in &self.0 {
            let (mark, name) = match step {
                Step::Key(name) => ("/", name),
                Step::Row(name) => ("/=", name),
            };
            whole.push_str(mark);
            whole.push_str(&name.replace('~', "~0").replace('/', "~1"));
        }
        whole
    }

    pub fn find<'a>(&self, content: &'a Content) -> Option<&'a Value> {
        let mut steps = self.0.iter();
        let Some(Step::Key(first)) = steps.next() else {
            return None;
        };
        steps.try_fold(content.get(first)?, |value, step| match step {
            Step::Key(key) => value.as_object()?.get(key),
            Step::Row(name) => Rows::of(value.as_array()?).ok()?.get(name),
        })
    }
}

/// `current` với những chỗ mà `takes_other` nhận thì lấy của `other`. Chỉ hỏi về những phần nằm trong
/// `fields`, mỗi chỗ khác nhau đúng một lần, theo thứ tự trong file.
pub fn choose(
    current: &Content,
    other: &Content,
    fields: &[String],
    mut takes_other: impl FnMut(&Spot) -> bool,
) -> Content {
    let mut spot = Spot(vec![]);
    let asked = |key: &String| fields.contains(key);
    objects(current, other, &asked, &mut spot, &mut takes_other)
}

type Takes<'a> = &'a mut dyn FnMut(&Spot) -> bool;

fn objects(
    current: &Content,
    other: &Content,
    asked: &dyn Fn(&String) -> bool,
    spot: &mut Spot,
    takes_other: Takes,
) -> Content {
    let added = other.keys().filter(|key| !current.contains_key(*key));
    let mut chosen = Map::new();
    for key in current.keys().chain(added) {
        let value = if asked(key) {
            spot.0.push(Step::Key(key.clone()));
            let value = values(current.get(key), other.get(key), spot, takes_other);
            spot.0.pop();
            value
        } else {
            current.get(key).cloned()
        };
        if let Some(value) = value {
            chosen.insert(key.clone(), value);
        }
    }
    chosen
}

fn values(current: Side, other: Side, spot: &mut Spot, takes_other: Takes) -> Option<Value> {
    if current == other {
        return current.cloned();
    }
    let is_whole = matches!(spot.0.last(), Some(Step::Key(key)) if WHOLE.contains(&key.as_str()));
    if let (false, Some(Value::Object(mine)), Some(Value::Object(theirs))) =
        (is_whole, current, other)
        // Body mỗi kiểu dùng những trường khác nhau, trộn hai kiểu thì không ra gì.
        && mine.get("type") == theirs.get("type")
    {
        let all = |_: &String| true;
        return Some(Value::Object(objects(
            mine,
            theirs,
            &all,
            spot,
            takes_other,
        )));
    }
    if !is_whole && let Some((mine, theirs)) = rows(current, other) {
        let mut chosen = vec![];
        for name in woven(&mine, &theirs) {
            let (mine, theirs) = (mine.get(&name), theirs.get(&name));
            spot.0.push(Step::Row(name));
            let is_other = mine != theirs && takes_other(spot);
            spot.0.pop();
            chosen.extend(if is_other { theirs } else { mine }.cloned());
        }
        let is_absent = chosen.is_empty() && (current.is_none() || other.is_none());
        return (!is_absent).then_some(Value::Array(chosen));
    }
    if takes_other(spot) { other } else { current }.cloned()
}

/// Hai danh sách tách được thành từng dòng. Không có danh sách nào cũng là danh sách trống.
fn rows<'a>(current: Side<'a>, other: Side<'a>) -> Option<(Rows<'a>, Rows<'a>)> {
    let list = |side: Side<'a>| -> Option<&'a [Value]> {
        match side {
            None => Some(&[]),
            Some(Value::Array(list)) => Some(list),
            Some(_) => None,
        }
    };
    let (mine, theirs) = (Rows::of(list(current)?).ok()?, Rows::of(list(other)?).ok()?);
    // Khác nhau ở thứ tự thì không dòng nào mang được chỗ khác đó.
    (mine.shared_with(&theirs) == theirs.shared_with(&mine)).then_some((mine, theirs))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn content(value: Value) -> Content {
        value.as_object().unwrap().clone()
    }

    fn pair() -> (Content, Content, Vec<String>) {
        let current = content(json!({
            "kind": "request",
            "url": "https://mine",
            "method": "GET",
            "headers": [
                { "name": "Accept", "value": "a" },
                { "name": "X/Trace", "value": "1" },
                { "name": "Only-Here", "value": "x" }
            ],
            "auth": { "type": "basic", "username": "me", "password": "p" },
            "body": { "type": "json", "text": "{}" }
        }));
        let other = content(json!({
            "kind": "request",
            "url": "https://theirs",
            "method": "GET",
            "headers": [
                { "name": "Accept", "value": "a" },
                { "name": "X/Trace", "value": "2", "enabled": false },
                { "name": "Only-There 📚", "value": "y" }
            ],
            "auth": { "type": "basic", "username": "you", "password": "q" },
            "body": { "type": "json", "text": "[]" },
            "params": [{ "name": "page", "value": "2" }]
        }));
        let fields = ["url", "headers", "auth", "body", "params"].map(str::to_owned);
        (current, other, fields.into())
    }

    fn keys(current: &Content, other: &Content, fields: &[String]) -> Vec<String> {
        let mut found = vec![];
        choose(current, other, fields, |spot| {
            found.push(spot.key());
            false
        });
        found
    }

    #[test]
    fn every_difference_is_asked_once_and_rows_are_asked_one_by_one() {
        let (current, other, fields) = pair();
        assert_eq!(
            keys(&current, &other, &fields),
            [
                "/url",
                "/headers/=X~1Trace",
                "/headers/=Only-There 📚",
                "/headers/=Only-Here",
                "/auth",
                "/body/text",
                "/params/=page",
            ]
        );
    }

    #[test]
    fn taking_nothing_or_everything_gives_back_either_version() {
        let (current, other, fields) = pair();
        assert_eq!(choose(&current, &other, &fields, |_| false), current);
        assert_eq!(choose(&current, &other, &fields, |_| true), other);
    }

    #[test]
    fn one_choice_leaves_the_other_places_alone() {
        let (current, other, fields) = pair();
        let mixed = choose(&current, &other, &fields, |spot| {
            ["/url", "/headers/=X~1Trace"].contains(&spot.key().as_str())
        });
        let mut wanted = current.clone();
        wanted["url"] = json!("https://theirs");
        wanted["headers"][1] = json!({ "name": "X/Trace", "value": "2", "enabled": false });
        assert_eq!(mixed, wanted);
    }

    #[test]
    fn a_place_is_found_again_in_both_versions() {
        let (current, other, fields) = pair();
        let mut shown = vec![];
        choose(&current, &other, &fields, |spot| {
            shown.push((spot.find(&current).cloned(), spot.find(&other).cloned()));
            false
        });
        assert_eq!(
            shown[0],
            (Some(json!("https://mine")), Some(json!("https://theirs")))
        );
        assert_eq!(shown[2].0, None);
        assert_eq!(shown[3].1, None);
    }

    #[test]
    fn lists_that_cannot_be_split_are_one_place() {
        let row = |name: &str, value: &str| json!({ "name": name, "value": value });
        let list = |rows: Value| content(json!({ "headers": rows }));
        let fields = ["headers".to_owned()];
        // Trùng tên, và chỉ khác thứ tự.
        for (mine, theirs) in [
            (
                json!([row("A", "1"), row("A", "2")]),
                json!([row("A", "3")]),
            ),
            (
                json!([row("A", "1"), row("B", "2")]),
                json!([row("B", "2"), row("A", "1")]),
            ),
        ] {
            assert_eq!(keys(&list(mine), &list(theirs), &fields), ["/headers"]);
        }
    }

    #[test]
    fn bodies_of_two_kinds_are_one_place() {
        let fields = ["body".to_owned()];
        let mine = content(json!({ "body": { "type": "json", "text": "{}" } }));
        let theirs = content(json!({ "body": { "type": "text", "text": "x" } }));
        assert_eq!(keys(&mine, &theirs, &fields), ["/body"]);
    }
}
