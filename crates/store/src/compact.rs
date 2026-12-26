//! Hai cách ghi cùng một kiểu dữ liệu: đủ mọi trường cho giao diện, và gọn cho file.
//!
//! Giao diện cần thấy đủ trường để không phải đoán giá trị mặc định. File thì ngược lại: chỉ ghi
//! những gì khác mặc định để người đọc và Git không phải nhìn các dòng thừa.

use std::cell::Cell;

use serde::Serialize;
use serde_json::Value;

thread_local! {
    static COMPACT: Cell<bool> = const { Cell::new(false) };
}

/// Bật chế độ gọn trong lúc ghi. Trả về chế độ cũ khi bị hủy, kể cả khi hàm ghi panic.
struct Guard(bool);

impl Guard {
    fn on() -> Self {
        Self(COMPACT.replace(true))
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        COMPACT.set(self.0);
    }
}

pub(crate) fn to_value<T: Serialize>(value: &T) -> Result<Value, serde_json::Error> {
    let _guard = Guard::on();
    serde_json::to_value(value)
}

fn compact() -> bool {
    COMPACT.get()
}

/// Đang ghi ở dạng gọn, cho những kiểu tự biết mặc định của mình.
pub(crate) fn is_on() -> bool {
    compact()
}

pub(crate) fn blank(text: &str) -> bool {
    compact() && text.is_empty()
}

pub(crate) fn none<T>(value: &Option<T>) -> bool {
    compact() && value.is_none()
}

pub(crate) fn no_items<T>(list: &[T]) -> bool {
    compact() && list.is_empty()
}

pub(crate) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    compact() && *value == T::default()
}

pub(crate) fn on(value: &bool) -> bool {
    compact() && *value
}

pub(crate) fn off(value: &bool) -> bool {
    compact() && !*value
}
