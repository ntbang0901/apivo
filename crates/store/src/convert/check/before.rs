//! The wording of blocks written before messages were English. Those blocks sit in users' files and are
//! recognized by writing them again byte for byte, so nothing here may change.

use super::{row::short, why::Why};
use crate::CheckDoc;

pub(super) const ABOUT: &str =
    "// Bảng Kiểm tra của s1post viết đoạn này. Sửa tay thì nó thành script thường.";

pub(super) const RUNTIME: &str = include_str!("runtime_before.js");

pub(super) fn why(why: &Why) -> String {
    match why {
        Why::UnknownKind => "bản app này chưa biết kiểu kiểm tra đó".into(),
        Why::NoComparison => "chưa chọn phép so".into(),
        Why::NoExpected => "chưa điền giá trị mong đợi".into(),
        Why::SchemaNotObject => "schema không phải một object JSON".into(),
        Why::HalfRange => "khoảng cần đủ hai đầu".into(),
        Why::BackwardsRange { from, to } => {
            format!("đầu khoảng {from} lớn hơn cuối khoảng {to}")
        }
        Why::NotANumber(value) => format!("giá trị mong đợi “{value}” không phải số"),
        Why::NoHeaderName => "chưa điền tên header".into(),
        Why::NoCookieName => "chưa điền tên cookie".into(),
        Why::NoSelector => "chưa điền bộ chọn CSS".into(),
        Why::NoXpath => "chưa điền XPath".into(),
        Why::NoExample => "chưa chọn ví dụ".into(),
        Why::MissingExample(name) => format!("request này không có ví dụ tên “{name}”"),
        Why::ExampleCut => "ví dụ chỉ giữ phần đầu của body nên không so được".into(),
        Why::ExampleBinary => "body của ví dụ là dữ liệu nhị phân nên không so được".into(),
        Why::VariableInJsonPath(path) => format!("JSONPath không nhận {{{{biến}}}}: {path}"),
        Why::BadJsonPath(path) => {
            format!("không đọc được JSONPath {path}; viết như $.items[0].id")
        }
        Why::BadXpath(path) => format!(
            "XPath {path} dùng cú pháp chưa được hỗ trợ; viết như //item[1]/name, //a/@href hoặc \
             //li[contains(., 'chữ')]"
        ),
    }
}

pub(super) fn title(row: &CheckDoc) -> String {
    if !row.name.trim().is_empty() {
        return row.name.trim().to_owned();
    }
    let path = short(row.path.trim());
    let value = row.expected();
    let value = match value.as_str() {
        "" => "\"\"".to_owned(),
        value => short(value),
    };
    let subject = match row.check.as_str() {
        "status" => "Mã trạng thái".into(),
        "time" => "Thời gian".into(),
        "size" => "Cỡ body".into(),
        "body" => "Body".into(),
        "header" => format!("Header {path}"),
        "cookie" => format!("Cookie {path}"),
        "json" | "schema" if path.is_empty() || path == "$" => "Body".into(),
        "json" | "schema" | "xpath" | "css" => path.clone(),
        "example" => return format!("Giống ví dụ đã lưu “{path}”"),
        other => return format!("Kiểm tra “{}”", short(other)),
    };
    if row.check == "schema" {
        return format!("{subject} đúng với JSON Schema");
    }
    let unit = match row.check.as_str() {
        "time" => " ms",
        "size" => " byte",
        _ => "",
    };
    let less = if row.check == "time" {
        "dưới"
    } else {
        "nhỏ hơn"
    };
    match row.op.as_str() {
        "equals" => format!("{subject} bằng {value}{unit}"),
        "notEquals" => format!("{subject} khác {value}{unit}"),
        "greater" => format!("{subject} lớn hơn {value}{unit}"),
        "less" => format!("{subject} {less} {value}{unit}"),
        "between" => format!(
            "{subject} trong khoảng {}{unit}",
            value.replace("..", " đến ")
        ),
        "contains" => format!("{subject} chứa {value}"),
        "notContains" => format!("{subject} không chứa {value}"),
        "matches" => format!("{subject} khớp {value}"),
        "startsWith" => format!("{subject} bắt đầu bằng {value}"),
        "endsWith" => format!("{subject} kết thúc bằng {value}"),
        "type" => format!("{subject} là {}", kind_name(&row.expected())),
        "exists" => format!("Có {}", lower_first(&subject)),
        "notExists" => format!("Không có {}", lower_first(&subject)),
        "empty" => format!("{subject} trống"),
        "notEmpty" => format!("{subject} không trống"),
        "length" => format!("{subject} có độ dài {value}"),
        "every" => format!("Mọi phần tử của {subject} bằng {value}"),
        "some" => format!("{subject} có phần tử bằng {value}"),
        other => format!("{subject} {}", short(other)),
    }
}

/// Lowers only the first letter of `Header`, `Cookie`, `Body`; paths stay as they are.
fn lower_first(subject: &str) -> String {
    for (upper, lower) in [("Header ", "header "), ("Cookie ", "cookie ")] {
        if let Some(rest) = subject.strip_prefix(upper) {
            return format!("{lower}{rest}");
        }
    }
    match subject {
        "Body" => "body".into(),
        other => other.into(),
    }
}

fn kind_name(kind: &str) -> String {
    match kind {
        "string" => "chuỗi",
        "number" => "số",
        "integer" => "số nguyên",
        "boolean" => "đúng/sai",
        "object" => "object",
        "array" => "mảng",
        "null" => "null",
        other => return short(other),
    }
    .to_owned()
}
