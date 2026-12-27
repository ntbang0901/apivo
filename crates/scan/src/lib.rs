//! Tìm mật khẩu, token và khóa nằm trần trong chữ.
//!
//! Crate này không mở file, không gọi mạng và không bao giờ trả giá trị tìm được: kết quả chỉ có vị
//! trí trong chữ đã đưa vào và một bản đã che. Nơi gọi giữ chữ gốc nên tự cắt lấy khi cần.

mod benign;
mod custom;
mod fields;
mod ignore;
mod mask;
mod random;
mod rules;
mod shapes;
mod walk;

use std::ops::Range;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
    Url,
    /// Chữ tự do: body, mô tả, file bất kỳ.
    Text,
    /// Mã nguồn, nơi `token = getToken()` không phải bí mật.
    Code,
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
        self.known
            .sort_by_key(|value| std::cmp::Reverse(value.len()));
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

    /// Bỏ những chỗ chồng nhau, và nâng độ chắc của chỗ trùng với một giá trị đã biết.
    fn settle(&self, text: &str, mut found: Vec<Candidate>) -> Vec<Finding> {
        let known: Vec<Range<usize>> = self
            .known
            .iter()
            .flat_map(|value| {
                let at = text.match_indices(value.as_str());
                at.map(|(start, value)| start..start + value.len())
            })
            .collect();
        found.extend(
            known
                .iter()
                .map(|range| Candidate::new(rule::KNOWN, Confidence::Certain, range.clone())),
        );
        if found.is_empty() {
            return vec![];
        }
        found.sort_by_key(|one| {
            let length = one.range.end - one.range.start;
            (std::cmp::Reverse((one.rank(), length)), one.range.start)
        });
        let mut kept: Vec<Candidate> = vec![];
        for one in found {
            let overlaps = |other: &Candidate| {
                one.range.start < other.range.end && other.range.start < one.range.end
            };
            if !kept.iter().any(overlaps) {
                kept.push(one);
            }
        }
        kept.sort_by_key(|one| one.range.start);
        let finish = |mut one: Candidate| {
            let is_known =
                |range: &Range<usize>| one.range.start < range.end && range.start < one.range.end;
            if known.iter().any(is_known) {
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
        kept.into_iter().map(finish).collect()
    }
}

#[cfg(test)]
mod tests;
