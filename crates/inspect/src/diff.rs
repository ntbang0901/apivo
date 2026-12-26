//! So hai nội dung: JSON thì so theo dữ liệu, chữ khác thì so theo dòng.

mod align;
mod answer;
mod lines;
mod path;
mod print;
mod tree;
mod walk;

use std::time::Duration;

pub use answer::{Answer, Answers, Body, HeaderChange, answers};
use path::Patterns;
use tree::Item;
use walk::Walk;

use crate::{
    guard::{self, Stopped},
    json,
};

/// Danh sách chỗ khác nhau chỉ giữ chừng này. Không ai đọc hết, còn số đếm thì vẫn đủ.
pub(crate) const MOST: usize = 1000;

/// So lỏng hay chặt tới đâu. Mặc định bỏ qua thứ tự khóa, giữ thứ tự mảng.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub key_order: bool,
    pub any_order: bool,
    /// Phần tử của mảng được ghép theo trường này, ví dụ `id`. Trống thì ghép theo độ giống nhau.
    pub key: String,
    /// Không so: đường dẫn trong body (`$.items[*].id`), một header (`header:Date`) hoặc `status`.
    pub ignored: Vec<String>,
    /// Chữ đứng thay cho giá trị bị che; chỗ đó khớp với mọi chữ. Trống thì không có chữ nào như vậy.
    pub hidden: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
    Order,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    Json,
    #[default]
    Text,
    Bytes,
    /// Một bên không còn body nên không so được.
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub kind: ChangeKind,
    /// JSONPath tới đúng chỗ đó, tính theo bản trái trừ khi chỉ bản phải mới có. Trống khi so theo dòng.
    pub path: String,
    /// Như trên nhưng chỉ số của mảng thành `[*]`, để bỏ qua cùng chỗ đó ở mọi phần tử.
    pub pattern: String,
    /// Giá trị đã cắt ngắn.
    pub left: Option<String>,
    pub right: Option<String>,
    /// Dòng trong `Diff::left` và `Diff::right`, tính từ 1.
    pub left_line: Option<usize>,
    pub right_line: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub form: Form,
    pub changes: Vec<Change>,
    /// Đếm cả những chỗ không còn nằm trong `changes`.
    pub count: usize,
    /// Hai bản để đặt cạnh nhau, đã xuống dòng và thụt lề như nhau.
    pub left: String,
    pub right: String,
    /// Bản phải đã được xếp lại cho giống thứ tự của bản trái.
    pub rearranged: bool,
    /// Những đoạn dòng không so, tính cả hai đầu.
    pub left_skipped: Vec<(usize, usize)>,
    pub right_skipped: Vec<(usize, usize)>,
    /// Những đường dẫn bỏ qua không đọc được.
    pub unread: Vec<String>,
    /// Vì sao không so theo dữ liệu được dù cả hai là JSON.
    pub problem: Option<String>,
}

/// Đường dẫn bỏ qua viết đúng chưa.
pub fn check(ignored: &str) -> Result<(), String> {
    path::read(ignored).map(drop)
}

/// Quá `limit` thì chuyển sang so theo dòng, và việc đó cũng có hạn chừng ấy.
pub fn texts(left: &str, right: &str, rules: &Rules, limit: Duration) -> Diff {
    let patterns = Patterns::new(&rules.ignored);
    let unread = patterns.unread.clone();
    let too_deep = [left, right]
        .iter()
        .any(|text| json::is_deeper_than(text, json::DEEPEST));
    let mut problem = None;
    if !too_deep {
        match guard::within(limit, || structured(left, right, rules, &patterns)) {
            Ok(Some(diff)) => return Diff { unread, ..diff },
            Ok(None) => {}
            Err(why) => problem = Some(explain(why).to_owned()),
        }
    }
    let pretty = |text: &str| json::pretty(text, "  ").ok();
    let diff = match (pretty(left), pretty(right)) {
        (Some(left), Some(right)) if problem.is_some() => {
            lines::compare(&left, &right, &rules.hidden, limit)
        }
        _ => lines::compare(left, right, &rules.hidden, limit),
    };
    Diff {
        unread,
        problem,
        ..diff
    }
}

fn explain(why: Stopped) -> &'static str {
    match why {
        Stopped::TooLong => "hai bản quá lớn để so theo dữ liệu nên đang so theo dòng",
        Stopped::TooDeep => "JSON này lồng nhau quá sâu nên đang so theo dòng",
        Stopped::TooBig | Stopped::Broken => {
            "app gặp lỗi khi so theo dữ liệu nên đang so theo dòng"
        }
    }
}

/// `None` khi một trong hai bên không phải là đúng một giá trị JSON.
fn structured(left: &str, right: &str, rules: &Rules, patterns: &Patterns) -> Option<Diff> {
    let (left, right) = (json::parse(left).ok()?, json::parse(right).ok()?);
    let left = Item::root(&left, rules, patterns);
    let mut right = Item::root(&right, rules, patterns);
    let mut walk = Walk::new(rules);
    walk.compare(&left, &mut right);
    let shown = (print::print(&left), print::print(&right));
    Some(walk.finish(shown))
}
