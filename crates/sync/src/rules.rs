//! Công tắc bỏ từng luật, chỉ có khi test, và số đếm những việc một lượt ghép đã làm.

#[cfg(feature = "broken-rules")]
thread_local! {
    static BROKEN: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// Bỏ một luật trên luồng này, để bài thử chứng minh luật đó có người canh.
#[cfg(feature = "broken-rules")]
pub fn break_rule(rule: Option<&'static str>) {
    BROKEN.set(rule);
}

#[cfg(feature = "broken-rules")]
pub(crate) fn broken(rule: &str) -> bool {
    BROKEN.get() == Some(rule)
}

#[cfg(not(feature = "broken-rules"))]
pub(crate) const fn broken(_: &str) -> bool {
    false
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Notes {
    /// Chỗ đụng nhau phải hỏi.
    pub questions: usize,
    /// Thứ được đưa về vì bên kia còn cần.
    pub revived: usize,
    /// Lần chuyển chỗ ở máy này không giữ được.
    pub place_lost: usize,
    pub merged_quietly: usize,
    pub put_aside: usize,
    pub undone: usize,
}
