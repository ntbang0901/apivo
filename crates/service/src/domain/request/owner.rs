//! Script nằm ở đâu, để bấm vào lỗi là tới đúng dòng.

use s1post_model::{Collection, Event, Listen, Node};
use s1post_script::ScriptError;
use s1post_store::check_titles;

/// Tên và ID của những nơi có script chạy cùng một request, từ collection xuống.
///
/// Engine chỉ nói tên của nơi chứa script, mà folder và request được phép trùng tên.
#[derive(Clone, Debug, Default)]
pub(crate) struct Owners {
    names: Vec<(String, String)>,
    /// Tên nơi chứa và tên test do bảng Kiểm tra của nơi đó sinh ra.
    checks: Vec<(String, String)>,
}

impl Owners {
    pub fn of(collection: &Collection, target: &str) -> Self {
        let mut path = vec![];
        find(&collection.nodes, target, &mut path);
        path.push((
            collection.name.clone(),
            collection.id.clone(),
            &collection.events[..],
        ));
        let checks = path.iter().flat_map(|(name, _, events)| {
            let after = events.iter().filter(|event| event.listen == Listen::Test);
            let titles = after.flat_map(|event| check_titles(&event.source));
            titles.map(move |title| (name.clone(), title))
        });
        Self {
            checks: checks.collect(),
            names: path
                .into_iter()
                .filter_map(|(name, id, _)| Some((name, id?)))
                .collect(),
        }
    }

    pub fn only(name: &str, id: &str) -> Self {
        Self {
            names: vec![(name.to_owned(), id.to_owned())],
            checks: vec![],
        }
    }

    /// Test này có do một dòng trong bảng Kiểm tra sinh ra không.
    pub fn is_check(&self, owner: &str, test: &str) -> bool {
        let mut checks = self.checks.iter();
        checks.any(|(name, title)| name == owner && title == test)
    }

    /// `None` khi không rõ là nơi nào.
    pub fn id(&self, name: &str) -> Option<String> {
        let mut found = self.names.iter().filter(|(own, _)| own == name);
        let (_, id) = found.next()?;
        found.all(|(_, other)| other == id).then(|| id.clone())
    }
}

type Step<'a> = (String, Option<String>, &'a [Event]);

fn find<'a>(nodes: &'a [Node], target: &str, path: &mut Vec<Step<'a>>) -> bool {
    nodes.iter().any(|node| match node {
        Node::Folder(folder) => {
            let inside = find(&folder.nodes, target, path);
            if inside {
                path.push((folder.name.clone(), folder.id.clone(), &folder.events));
            }
            inside
        }
        Node::Item(item) => {
            let found = item.id.as_deref() == Some(target);
            if found {
                path.push((item.name.clone(), item.id.clone(), &item.events));
            }
            found
        }
    })
}

/// Dòng gần chỗ hỏng nhất trong script của người dùng, tính từ 1.
pub(super) fn line(error: &ScriptError) -> Option<u32> {
    frame(error).map(|(_, line)| line)
}

/// Tên nơi chứa script làm hỏng.
pub(super) fn blamed(error: &ScriptError) -> Option<String> {
    let (script, _) = frame(error)?;
    script.rsplit_once('/').map(|(owner, _)| owner.to_owned())
}

/// Tên script, dạng `Đăng nhập/test`, và số dòng.
fn frame(error: &ScriptError) -> Option<(&str, u32)> {
    let stack = error.stack.as_deref()?;
    // Câu báo lỗi đứng trước và có thể dài nhiều dòng.
    let frame = stack
        .lines()
        .find_map(|line| line.strip_prefix("    at "))?;
    let mut parts = match frame.strip_suffix(')') {
        Some(named) => named.split_once(" (")?.1,
        None => frame,
    }
    .rsplitn(3, ':');
    let _column: u32 = parts.next()?.parse().ok()?;
    let line = parts.next()?.parse().ok()?;
    Some((parts.next()?, line))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_name_used_twice_points_nowhere() {
        let collection = Collection::from_value(&json!({
            "info": { "name": "Kho", "_postman_id": "c" },
            "item": [
                { "name": "Đơn", "id": "f", "item": [
                    { "name": "Xem", "id": "r", "request": { "url": "/" } },
                    { "name": "Kho", "id": "k", "request": { "url": "/" } },
                ] },
                { "name": "Xem", "id": "khac", "request": { "url": "/" } },
            ],
        }))
        .unwrap();
        let owners = Owners::of(&collection, "r");
        assert_eq!(owners.id("Xem").as_deref(), Some("r"));
        assert_eq!(owners.id("Đơn").as_deref(), Some("f"));
        assert_eq!(owners.id("Kho").as_deref(), Some("c"));
        assert_eq!(owners.id("Lạ"), None);
        assert_eq!(Owners::of(&collection, "k").id("Kho"), None);
    }

    #[test]
    fn the_first_frame_gives_the_line() {
        let error = |stack: Option<&str>| ScriptError {
            name: "Error".into(),
            message: "x".into(),
            stack: stack.map(Into::into),
        };
        let deep = "Error: a\nb:9:9\n    at kiem (Đơn: mới/test:12:5)\n    at Đơn: mới/test:20:1";
        assert_eq!(line(&error(Some(deep))), Some(12));
        assert_eq!(blamed(&error(Some(deep))).as_deref(), Some("Đơn: mới"));
        assert_eq!(line(&error(Some("Error: x\n    at Đơn/test:3:1"))), Some(3));
        assert_eq!(line(&error(Some("Error: x"))), None);
        assert_eq!(line(&error(None)), None);
    }
}
