//! `s1post collection score`: collection sẵn sàng cho AI agent tới đâu. Agent chỉ biết những gì ghi
//! trong collection, nên chấm theo những thứ nó cần để gọi đúng API.

use std::path::Path;

use anyhow::Result;
use s1post_store::{BodyKind, Doc, Kind, RequestDoc, Tree};
use serde_json::{Value, json};

use super::{find, out::Out, space::Space};
use crate::output::{self, Access};

struct Check {
    id: &'static str,
    /// Điều còn thiếu, nói theo cách người dùng sửa.
    title: &'static str,
    weight: u32,
    passed: u32,
    total: u32,
    /// Nơi chưa đạt.
    missing: Vec<String>,
}

impl Check {
    fn new(id: &'static str, weight: u32, title: &'static str) -> Self {
        Self {
            id,
            title,
            weight,
            passed: 0,
            total: 0,
            missing: vec![],
        }
    }

    fn see(&mut self, passed: bool, place: &str) {
        self.total += 1;
        match passed {
            true => self.passed += 1,
            false => self.missing.push(place.to_owned()),
        }
    }

    fn view(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "weight": self.weight,
            "passed": self.passed,
            "total": self.total,
            "missing": self.missing,
        })
    }
}

/// Tên mặc định, không nói request làm gì.
const UNNAMED: [&str; 5] = [
    "new request",
    "request",
    "untitled",
    "untitled request",
    "yêu cầu mới",
];

fn checks() -> [Check; 7] {
    [
        Check::new("requestDescription", 25, "Request chưa có mô tả"),
        Check::new("examples", 20, "Request chưa có ví dụ response"),
        Check::new("parameterDescription", 15, "Tham số chưa có mô tả"),
        Check::new("name", 10, "Tên request không nói nó làm gì"),
        Check::new("tests", 10, "Request chưa có test hay phép kiểm"),
        Check::new("baseUrl", 10, "Địa chỉ gõ cứng, chưa dùng biến cho máy chủ"),
        Check::new(
            "collectionDescription",
            10,
            "Collection và folder chưa có mô tả",
        ),
    ]
}

fn look(tree: &Tree, space: &Space, checks: &mut [Check; 7]) {
    let [described, examples, parameters, name, tests, base, groups] = checks;
    let place = find::address(&space.files, &tree.id);
    match tree.doc.as_ref() {
        Doc::Collection(doc) => groups.see(!doc.description.trim().is_empty(), &place),
        Doc::Folder(doc) => groups.see(!doc.description.trim().is_empty(), &place),
        Doc::Request(doc) => {
            described.see(!doc.description.trim().is_empty(), &place);
            examples.see(!doc.examples.is_empty(), &place);
            let params = doc.params.iter().chain(&doc.path_params);
            for param in params.filter(|param| param.enabled) {
                let said = !param.description.trim().is_empty();
                parameters.see(said, &format!("{place}: {}", param.name));
            }
            name.see(says_something(&doc.name, doc), &place);
            let tested = !doc.scripts.after_response.trim().is_empty() || !doc.checks.is_empty();
            tests.see(tested, &place);
            base.see(doc.url.trim_start().starts_with("{{"), &place);
        }
        _ => {}
    }
    for child in &tree.children {
        look(child, space, checks);
    }
}

fn says_something(name: &str, doc: &RequestDoc) -> bool {
    let name = find::folded(name);
    !(name.is_empty()
        || UNNAMED.contains(&name.as_str())
        || name == find::folded(&doc.url)
        || name == find::folded(&doc.method)
        // Chỉ có địa chỉ thì agent đã đọc được từ chính nó.
        || (doc.body.kind == BodyKind::None && name.starts_with("http")))
}

pub fn run(
    space: &Space,
    out: &Out,
    id: &str,
    min: Option<u8>,
    export: Option<&Path>,
) -> Result<u8> {
    let tree = space.files.tree(id)?;
    let mut all = checks();
    look(&tree, space, &mut all);
    let others = count_others(&tree);
    // Mục không có gì để chấm thì không kéo điểm lên hay xuống.
    let seen = || all.iter().filter(|check| check.total > 0);
    let weight: u32 = seen().map(|check| check.weight).sum();
    let gained: f64 = seen()
        .map(|check| f64::from(check.weight) * f64::from(check.passed) / f64::from(check.total))
        .sum();
    let score = match weight {
        0 => 0,
        weight => (gained * 100.0 / f64::from(weight)).round() as u8,
    };
    let name = tree.doc.name();
    let json = json!({
        "collection": name,
        "score": score,
        "minScore": min,
        "checks": seen().map(Check::view).collect::<Vec<_>>(),
        "skipped": others,
    });
    if let Some(file) = export {
        let checks: Vec<&Check> = seen().collect();
        output::save(file, Access::Shared, html(name, score, &checks))?;
    }
    out.emit(&json, || {
        let mut lines = vec![format!("{name}: {score}/100")];
        // Sửa thứ kéo điểm xuống nhiều nhất trước.
        let mut failing: Vec<&Check> = seen().filter(|check| !check.missing.is_empty()).collect();
        failing.sort_by_key(|check| {
            std::cmp::Reverse(check.weight * (check.total - check.passed) * 100 / check.total)
        });
        for check in failing {
            let count = check.missing.len();
            lines.push(format!("\n{} ({count}/{})", check.title, check.total));
            lines.extend(
                check
                    .missing
                    .iter()
                    .take(10)
                    .map(|place| format!("  {place}")),
            );
            if count > 10 {
                lines.push(format!("  … và {} chỗ nữa, xem bằng --json", count - 10));
            }
        }
        lines.join("\n")
    })?;
    if others > 0 {
        out.note(&format!("Bỏ qua {others} mục không phải request HTTP"));
    }
    Ok(u8::from(min.is_some_and(|min| score < min)))
}

/// Một trang đứng một mình. Tên trong collection có thể do file người khác mang tới nên phải thoát.
fn html(name: &str, score: u8, checks: &[&Check]) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let mut sections = String::new();
    for check in checks {
        let missing: String = check
            .missing
            .iter()
            .map(|place| format!("<li>{}</li>", escape(place)))
            .collect();
        sections += &format!(
            "<h2>{} <small>đạt {}/{}</small></h2>\n<ul>{missing}</ul>\n",
            escape(check.title),
            check.passed,
            check.total
        );
    }
    let name = escape(name);
    format!(
        "<!doctype html>\n<html lang=\"vi\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n\
         <title>{name}: {score}/100</title>\n\
         <style>body{{font:15px system-ui,sans-serif;max-width:720px;margin:32px auto;padding:0 16px}}\
         h2{{font-size:16px;margin-top:24px}}small{{color:#666;font-weight:400}}</style>\n\
         </head>\n<body>\n<h1>{name}: {score}/100</h1>\n\
         <p>Coding agent chỉ biết những gì ghi trong collection. Mục dưới đây kể những chỗ còn thiếu.</p>\n\
         {sections}</body>\n</html>\n"
    )
}

fn count_others(tree: &Tree) -> usize {
    let kind = tree.doc.kind();
    let own = usize::from(kind.is_item() && kind != Kind::Request);
    own + tree.children.iter().map(count_others).sum::<usize>()
}
