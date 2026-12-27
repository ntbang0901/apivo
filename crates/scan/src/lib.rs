//! Tìm mật khẩu, token và khóa nằm trần trong chữ.
//!
//! Crate này không mở file, không gọi mạng và không bao giờ trả giá trị tìm được: kết quả chỉ có vị
//! trí trong chữ đã đưa vào và một bản đã che. Nơi gọi giữ chữ gốc nên tự cắt lấy khi cần.

mod benign;
mod comments;
mod custom;
mod fields;
mod ignore;
mod mask;
mod random;
mod rules;
mod shapes;
mod walk;

use std::{cmp::Reverse, collections::BTreeMap, ops::Range};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use comments::comments;
pub use custom::{CustomPattern, PATTERNS_KEY, PatternProblem};
pub use ignore::{IGNORE_FILE, Ignored, Ignores, SHORT, hash, new_salt};
pub use mask::mask_match;
pub use rules::manage_page;
pub use shapes::kinds;
pub use walk::{Piece, walk};

/// Độ chắc đây là bí mật, chắc nhất đứng cuối.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "ScanConfidence")]
pub enum Confidence {
    /// Chuỗi trông ngẫu nhiên ở chỗ đáng ngờ.
    Low,
    /// Ô có tên nhạy cảm chứa chữ viết thẳng.
    Medium,
    /// Đúng dạng khóa của một nhà cung cấp.
    High,
    /// Trùng với giá trị đang nằm trong biến bí mật hay két.
    Certain,
}

/// Các loại không thuộc riêng nhà cung cấp nào.
pub mod rule {
    pub const KNOWN: &str = "known";
    pub const FIELD: &str = "field";
    pub const RANDOM: &str = "random";
    pub const CUSTOM: &str = "custom";
    pub const PRIVATE_KEY: &str = "private-key";
    pub const JWT: &str = "jwt";
    pub const CONNECTION: &str = "connection";
    pub const URL_PASSWORD: &str = "url-password";
}

/// Đoạn chữ nằm ở đâu, để biết nên đọc nó thế nào.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context<'a> {
    /// Giá trị của một ô có tên: header, tham số, biến, ô xác thực.
    Field(&'a str),
    /// Như `Field`, của một ô luôn giữ bí mật dù tên nó là gì, như giá trị của xác thực bằng API key.
    Secret(&'a str),
    Url,
    /// Chữ tự do: body, mô tả, file bất kỳ.
    Text,
    /// Mã nguồn, nơi `token = getToken()` không phải bí mật.
    Code,
}

impl<'a> Context<'a> {
    /// Tên header, tham số hay biến của ô, trống khi ô không có tên.
    pub fn name(self) -> &'a str {
        match self {
            Self::Field(name) | Self::Secret(name) => name,
            Self::Url | Self::Text | Self::Code => "",
        }
    }
}

/// Một chỗ nghi là bí mật.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    /// Tên loại khóa của nhà cung cấp, hoặc tên mẫu riêng. Trống ở các loại chung.
    pub label: String,
    pub confidence: Confidence,
    /// Vị trí tính theo byte trong chữ đã đưa vào.
    pub range: Range<usize>,
    pub masked: String,
}

impl Finding {
    /// Tên loại để in ra dòng lệnh.
    pub fn kind_name(&self) -> String {
        let generic = match self.rule {
            rule::KNOWN => "giá trị của biến bí mật hoặc két",
            rule::FIELD => "giá trị viết thẳng trong ô nhạy cảm",
            rule::RANDOM => "chuỗi ngẫu nhiên đáng ngờ",
            rule::PRIVATE_KEY => "khóa riêng",
            rule::JWT => "JWT",
            rule::CONNECTION => "chuỗi kết nối có mật khẩu",
            rule::URL_PASSWORD => "mật khẩu trong địa chỉ",
            _ => return self.label.clone(),
        };
        generic.to_owned()
    }
}

/// Một ô có tên trong một file chỉ được xét nguyên văn.
#[derive(Clone, Copy, Debug)]
pub struct NamedField<'a> {
    /// Tên của thứ chứa ô, để người đọc tìm ra nó.
    pub owner: &'a str,
    pub name: &'a str,
    pub value: &'a str,
}

/// Một chỗ tìm được khi xét nguyên văn cả file.
pub struct Found<'a> {
    /// Ô chứa nó, `None` khi nó nằm ở chỗ khác trong file.
    pub field: Option<NamedField<'a>>,
    pub value: String,
    /// Vị trí tính trong cả file.
    pub finding: Finding,
}

/// Một chỗ tìm được, trước khi bỏ những chỗ chồng nhau.
struct Candidate {
    rule: &'static str,
    label: String,
    confidence: Confidence,
    range: Range<usize>,
}

impl Candidate {
    fn new(rule: &'static str, confidence: Confidence, range: Range<usize>) -> Self {
        Self {
            rule,
            label: String::new(),
            confidence,
            range,
        }
    }

    /// Hai cách đọc cùng thấy một chỗ thì cách nói được nhiều hơn thắng.
    fn rank(&self) -> u8 {
        match self.rule {
            rule::RANDOM => 0,
            rule::FIELD => 1,
            rule::CUSTOM => 3,
            rule::KNOWN => 2,
            _ => 4,
        }
    }
}

type IsSecretName = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// Bộ tìm đã chuẩn bị sẵn, dùng lại được cho nhiều đoạn chữ.
pub struct Scanner {
    is_secret_name: IsSecretName,
    /// Giá trị của biến bí mật và két, dài đứng trước.
    known: Vec<String>,
    custom: Vec<custom::Compiled>,
    shapes: shapes::Index,
}

/// Ngắn hơn thì trùng chữ thường quá nhiều để coi là lộ.
const SHORTEST_KNOWN: usize = 6;
/// Ngắn hơn thì phải đứng riêng: mật khẩu `vietnam` không nằm trong chữ `vietnamese`.
const UNMISTAKABLE: usize = 16;

fn stands_apart(text: &str, range: &Range<usize>) -> bool {
    let joins = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    range.len() >= UNMISTAKABLE
        || !joins(text[..range.start].chars().next_back())
            && !joins(text[range.end..].chars().next())
}

impl Scanner {
    /// `is_secret_name` cho biết một tên header, tham số hay biến có nghe như của bí mật không. App và
    /// dòng lệnh đưa vào đúng danh sách mà chúng dùng để che, để hai bên không lệch nhau.
    pub fn new(is_secret_name: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        Self {
            is_secret_name: Box::new(is_secret_name),
            known: vec![],
            custom: vec![],
            shapes: shapes::Index::new(),
        }
    }

    #[must_use]
    pub fn known(mut self, values: impl IntoIterator<Item = String>) -> Self {
        let values = values
            .into_iter()
            .filter(|value| value.chars().count() >= SHORTEST_KNOWN && !benign::is_benign(value));
        self.known.extend(values);
        self.known.sort_by_key(|value| Reverse(value.len()));
        self.known.dedup();
        self
    }

    /// Mẫu nào viết hỏng thì bỏ qua: nó đã được kiểm lúc lưu.
    #[must_use]
    pub fn custom(mut self, patterns: &[CustomPattern]) -> Self {
        let enabled = patterns.iter().filter(|pattern| pattern.enabled);
        self.custom
            .extend(enabled.filter_map(|pattern| custom::Compiled::new(pattern).ok()));
        self
    }

    /// Các chỗ nghi ngờ, theo thứ tự trong chữ và không chồng lên nhau.
    pub fn scan(&self, text: &str, context: Context<'_>) -> Vec<Finding> {
        let mut found = vec![];
        self.shapes.find(text, &mut found);
        fields::find(text, context, &*self.is_secret_name, &mut found);
        for pattern in &self.custom {
            pattern.find(text, &mut found);
        }
        self.settle(text, found)
    }

    /// Xét nguyên văn một file mà đã biết những ô viết trong đó, theo đúng thứ tự: trong
    /// `value: abc` không có gì cho thấy đây là ô của header nào.
    pub fn scan_with_fields<'a>(
        &self,
        text: &str,
        fields: impl IntoIterator<Item = NamedField<'a>>,
    ) -> Vec<Found<'a>> {
        let mut found: Vec<Found<'a>> = vec![];
        let mut after = 0;
        for field in fields.into_iter().filter(|field| !field.value.is_empty()) {
            let start = text[after..].find(field.value).map(|at| after + at);
            for mut finding in self.scan(field.value, Context::Field(field.name)) {
                let value = field.value[finding.range.clone()].to_owned();
                finding.range = match start {
                    Some(start) => start + finding.range.start..start + finding.range.end,
                    // Trong file nó được viết bằng ký tự thoát, nên chỉ biết là nằm sau chỗ này.
                    None => after..after,
                };
                found.push(Found {
                    field: Some(field),
                    value,
                    finding,
                });
            }
            after = start.map_or(after, |start| start + field.value.len());
        }
        let rest = self.scan(text, Context::Text).into_iter().filter(|one| {
            !found.iter().any(|other| {
                let other = &other.finding.range;
                other.start < one.range.end && one.range.start < other.end
            })
        });
        let rest: Vec<_> = rest
            .map(|finding| Found {
                field: None,
                value: text[finding.range.clone()].to_owned(),
                finding,
            })
            .collect();
        found.extend(rest);
        found.sort_by_key(|one| one.finding.range.start);
        found
    }

    /// Bỏ những chỗ chồng nhau, và nâng độ chắc của chỗ trùng với một giá trị đã biết.
    fn settle(&self, text: &str, mut found: Vec<Candidate>) -> Vec<Finding> {
        let known = self.known_in(text);
        found.extend(
            known
                .iter()
                .map(|range| Candidate::new(rule::KNOWN, Confidence::Certain, range.clone())),
        );
        found.retain(|one| !one.range.is_empty());
        if found.is_empty() {
            return vec![];
        }
        found.sort_by_key(|one| (Reverse((one.rank(), one.range.len())), one.range.start));
        // Những chỗ đã giữ không chồng nhau, nên chỉ cần so với chỗ đứng ngay trước điểm cuối.
        let mut kept = BTreeMap::<usize, Candidate>::new();
        for one in found {
            let before = kept.range(..one.range.end).next_back();
            if before.is_none_or(|(_, other)| other.range.end <= one.range.start) {
                kept.insert(one.range.start, one);
            }
        }
        let finish = |mut one: Candidate| {
            let next = known.partition_point(|range| range.end <= one.range.start);
            if known
                .get(next)
                .is_some_and(|range| range.start < one.range.end)
            {
                one.confidence = Confidence::Certain;
            }
            Finding {
                masked: mask::mask(one.rule, &text[one.range.clone()]),
                rule: one.rule,
                label: one.label,
                confidence: one.confidence,
                range: one.range,
            }
        };
        kept.into_values().map(finish).collect()
    }

    /// Những chỗ viết một giá trị đã biết, xếp theo thứ tự và không chồng nhau.
    fn known_in(&self, text: &str) -> Vec<Range<usize>> {
        let mut places: Vec<Range<usize>> = self
            .known
            .iter()
            .flat_map(|value| text.match_indices(value.as_str()))
            .map(|(start, value)| start..start + value.len())
            .filter(|range| stands_apart(text, range))
            .collect();
        places.sort_by_key(|range| (range.start, Reverse(range.end)));
        let mut end = 0;
        places.retain(|range| {
            let is_apart = range.start >= end;
            if is_apart {
                end = range.end;
            }
            is_apart
        });
        places
    }
}

#[cfg(test)]
mod tests;
