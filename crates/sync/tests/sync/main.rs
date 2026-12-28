//! Mô phỏng nhiều máy cùng làm một workspace, và test tay cho những luật mô phỏng khó chạm tới.
//!
//! `S1POST_SIM=100000` để chạy dài. `S1POST_SIM_ONE=back:1803` chạy lại một chuỗi.

mod beside;
mod big;
mod files;
mod hand;
mod mem;
mod server;
mod sim;

use std::cell::Cell;

thread_local! {
    /// Luật mà lớp bọc quanh server đang bỏ trên luồng này.
    static BROKEN_SERVER: Cell<Option<&'static str>> = const { Cell::new(None) };
}

pub fn is_broken(rule: &str) -> bool {
    BROKEN_SERVER.get() == Some(rule)
}

/// Bỏ một luật, của máy khách hay của lớp bọc quanh server, trên luồng này.
pub fn break_rule(rule: Option<&'static str>) {
    s1post_sync::break_rule(rule);
    BROKEN_SERVER.set(rule);
}
