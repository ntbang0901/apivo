//! Mẫu riêng của người dùng: một biểu thức chính quy có tên.

use std::{
    ops::Range,
    time::{Duration, Instant},
};

use s1post_inspect::find::{Finder, Query};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Candidate, Confidence, rule::CUSTOM};

/// Khóa của những mẫu này trong kho trạng thái của máy, app ghi và dòng lệnh đọc.
pub const PATTERNS_KEY: &str = "scanPatterns";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CustomPattern {
    pub id: String,
    pub name: String,
    /// Phần bí mật là nhóm trong ngoặc đầu tiên, không có nhóm thì là cả chỗ khớp.
    pub regex: String,
    pub enabled: bool,
}

/// Vì sao một mẫu không dùng được.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternProblem {
    /// Lời giải thích và vị trí sai, tính theo ký tự từ 0.
    Syntax(String, usize),
    /// Khớp cả chữ thường ngày, nên sẽ báo ở khắp nơi.
    TooBroad,
    Slow,
}

impl std::fmt::Display for PatternProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(message, at) => write!(f, "{message} (ký tự thứ {})", at + 1),
            Self::TooBroad => f.write_str("mẫu khớp cả chữ thường ngày nên sẽ báo ở khắp nơi"),
            Self::Slow => f.write_str("mẫu chạy quá chậm trên đoạn chữ dài"),
        }
    }
}

/// Chữ bình thường trong một request. Mẫu khớp được ở đây là quá rộng.
const ORDINARY: &str =
    "GET /users HTTP/1.1\nAccept: application/json\n{\"name\": \"An\", \"age\": 30}";
/// Đoạn chữ dễ làm biểu thức thử đi thử lại.
const HARD: [(&str, &str); 3] = [("a", "!"), ("a1-", "?"), ("ab ", "#")];
const HARD_LENGTH: usize = 4000;
const SLOW: Duration = Duration::from_millis(500);

pub(crate) struct Compiled {
    name: String,
    finder: Finder,
}

impl Compiled {
    pub fn new(pattern: &CustomPattern) -> Result<Self, PatternProblem> {
        let query = Query {
            text: pattern.regex.clone(),
            case: true,
            marks: true,
            word: false,
            regex: true,
        };
        let finder =
            Finder::new(&query).map_err(|error| PatternProblem::Syntax(error.message, error.at))?;
        Ok(Self {
            name: pattern.name.clone(),
            finder,
        })
    }

    pub fn find(&self, text: &str, found: &mut Vec<Candidate>) {
        // Đoạn chữ nào làm mẫu phải thử quá lâu thì bỏ qua đoạn đó.
        let Ok(hits) = self.finder.find(text) else {
            return;
        };
        found.extend(hits.into_iter().map(|hit| {
            let group = hit.groups.into_iter().next().flatten();
            let range = group.filter(|group| !group.is_empty()).unwrap_or(hit.range);
            Candidate {
                label: self.name.clone(),
                ..Candidate::new(CUSTOM, Confidence::High, range)
            }
        }));
    }
}

impl CustomPattern {
    /// Những chỗ mẫu này khớp trong một đoạn chữ, để thử trước khi bật.
    pub fn matches(&self, text: &str) -> Result<Vec<Range<usize>>, PatternProblem> {
        let mut found = vec![];
        Compiled::new(self)?.find(text, &mut found);
        Ok(found.into_iter().map(|one| one.range).collect())
    }

    /// Kiểm trước khi lưu: viết đúng, không quá rộng, không quá chậm.
    pub fn check(&self) -> Result<(), PatternProblem> {
        let compiled = Compiled::new(self)?;
        let matches = |text: &str| compiled.finder.find(text).map(|hits| !hits.is_empty());
        let started = Instant::now();
        for (piece, end) in HARD {
            let text = piece.repeat(HARD_LENGTH / piece.len()) + end;
            matches(&text).map_err(|_| PatternProblem::Slow)?;
            if started.elapsed() > SLOW {
                return Err(PatternProblem::Slow);
            }
        }
        if matches(ORDINARY).map_err(|_| PatternProblem::Slow)? {
            return Err(PatternProblem::TooBroad);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(regex: &str) -> CustomPattern {
        CustomPattern {
            id: "1".into(),
            name: "Khóa nội bộ".into(),
            regex: regex.into(),
            enabled: true,
        }
    }

    #[test]
    fn patterns_that_would_hurt_are_refused_with_a_reason() {
        assert!(pattern("ACME-[0-9a-f]{12}").check().is_ok());
        assert!(pattern("acme_key=(\\w{16,})").check().is_ok());
        assert!(matches!(
            pattern("ACME-(").check(),
            Err(PatternProblem::Syntax(..))
        ));
        assert_eq!(pattern("\\w+").check(), Err(PatternProblem::TooBroad));
        assert_eq!(pattern("(a+)+\\1$").check(), Err(PatternProblem::Slow));
    }
}
