//! Lỗi trong file .proto, nói lại bằng tiếng Việt.

/// Câu nào không quen thì để nguyên: câu tiếng Anh vẫn hơn một câu dịch sai.
pub(super) fn told(text: &str) -> String {
    known(text).unwrap_or_else(|| text.to_owned())
}

fn known(text: &str) -> Option<String> {
    if let Some(rest) = text.strip_prefix("expected ") {
        return expected(rest);
    }
    if let Some(fixed) = fixed(text) {
        return Some(fixed.to_owned());
    }
    if let Some(cycle) = text.strip_prefix("import cycle detected: ") {
        return Some(format!("các file import vòng lại nhau: {cycle}"));
    }
    let (before, rest) = text.split_once('\'')?;
    let (name, after) = rest.rsplit_once('\'')?;
    Some(match (before, after) {
        ("name ", " is not defined") => format!("không có kiểu nào tên '{name}'"),
        ("name ", " is defined twice") => format!("tên '{name}' được khai hai lần"),
        ("field number ", " is already used") => format!("số '{name}' đã có trường khác dùng"),
        ("enum number ", " has already been used") => {
            format!("số '{name}' đã có giá trị enum khác dùng")
        }
        ("invalid field number ", "") => format!("số trường '{name}' không hợp lệ"),
        ("unknown syntax ", "") => {
            format!("không có syntax '{name}', chỉ có 'proto2' và 'proto3'")
        }
        ("option field ", " is not defined") => format!("không có option nào tên '{name}'"),
        ("name ", "") => {
            let (name, file) = name.split_once("' is already defined in file '")?;
            format!("tên '{name}' đã khai trong file '{file}'")
        }
        _ => return None,
    })
}

fn expected(rest: &str) -> Option<String> {
    if let Some(wanted) = rest.strip_suffix(", but reached end of file") {
        return Some(format!("cần {}, nhưng file hết ở đây", wants(wanted)));
    }
    let (wanted, found) = rest.split_once(", but found ")?;
    if found == "'edition'" {
        return Some("file này viết theo edition, app chưa đọc được. Dùng proto3 hoặc hỏi server bằng reflection".into());
    }
    Some(format!("cần {}, nhưng gặp {found}", wants(wanted)))
}

fn wants(list: &str) -> String {
    const WORDS: [(&str, &str); 15] = [
        (" or ", " hoặc "),
        ("a message field", "một trường message"),
        ("reserved range", "dải số reserved"),
        ("a field type", "kiểu của trường"),
        ("a type name", "tên kiểu"),
        ("an identifier", "một tên"),
        ("a string literal", "một chuỗi trong dấu nháy"),
        ("string terminator", "dấu nháy đóng chuỗi"),
        ("comment terminator", "dấu đóng chú thích"),
        ("a positive integer", "một số nguyên dương"),
        ("an integer", "một số nguyên"),
        ("a numeric literal", "một số"),
        ("a string", "một chuỗi"),
        (" string", " chuỗi"),
        ("a constant", "một giá trị"),
    ];
    WORDS
        .iter()
        .fold(list.to_owned(), |text, (from, to)| text.replace(from, to))
}

fn fixed(text: &str) -> Option<&'static str> {
    Some(match text {
        "invalid token" => "có ký tự không dùng được ở đây",
        "unterminated string" => "chuỗi thiếu dấu nháy đóng",
        "integer is too large" => "số quá lớn",
        "invalid identifier" => "tên chỉ gồm chữ không dấu, số và dấu gạch dưới",
        "multiple package names specified" => "package được khai hai lần",
        "the first value for proto3 enums must be 0" => {
            "giá trị đầu tiên của enum trong proto3 phải là 0"
        }
        "enums must have at least one value" => "enum phải có ít nhất một giá trị",
        "default values are not allowed in proto3" => "proto3 không cho đặt giá trị mặc định",
        "required fields are not allowed in proto3 syntax" => "proto3 không có trường required",
        "groups are not allowed in proto3 syntax" => "proto3 không có group",
        "map fields cannot have labels" => "trường map không đi kèm repeated hay optional",
        "oneof fields cannot have labels" => {
            "trường trong oneof không đi kèm repeated hay optional"
        }
        "fields must have a label with proto2 syntax (expected one of 'optional', 'repeated' or 'required')" => {
            "trong proto2 mỗi trường phải có optional, repeated hoặc required; file proto3 thì cần dòng syntax = \"proto3\" ở đầu"
        }
        _ => return None,
    })
}
