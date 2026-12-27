//! Tính giờ chạy của một lịch, và giữ máy thức trong lúc chạy.
//!
//! Crate này không biết tới app: không đọc file, không gọi mạng, giờ hiện tại luôn do nơi gọi đưa vào.
//! Mọi mốc giờ là mili giây từ 1970.

mod awake;
mod fields;
mod schedule;

pub use awake::{Awake, keep_awake, keep_responsive};
pub use schedule::{MOST_SLOTS, Schedule, ScheduleError, Slots, local_timezone};
