//! Tùy chọn của nhóm lệnh `s1post mock`, trừ `run`.

use std::path::PathBuf;

use clap::{Args, ValueEnum};

use super::values::at_least_one;

#[derive(Args, Debug)]
pub struct GenerateArgs {
    /// Collection (tên, ID, thư mục hay file Postman), tài liệu API (file hay link), dataset (tên, ID
    /// hay file .yaml), hoặc file CSV, JSON. Bỏ trống thì ra giỏ hàng mẫu
    #[arg(
        value_name = "NGUỒN",
        help_heading = "Đối số",
        conflicts_with = "update"
    )]
    pub sources: Vec<String>,
    /// static: mỗi địa chỉ một câu cố định. stateful: thêm, sửa, xóa được. Mặc định static, riêng
    /// file dữ liệu là stateful
    #[arg(
        long,
        value_name = "KIỂU",
        hide_possible_values = true,
        help_heading = "Sinh code"
    )]
    pub mode: Option<GenerateMode>,
    /// Tên của mock
    #[arg(long, value_name = "TÊN", help_heading = "Sinh code")]
    pub name: Option<String>,
    /// Cổng ghi vào mock
    #[arg(short = 'p', long, value_name = "CỔNG", value_parser = clap::value_parser!(u16).range(1..), help_heading = "Sinh code")]
    pub port: Option<u16>,
    /// Nguồn đổi mà code chưa bị sửa tay thì app tự sinh lại
    #[arg(long, help_heading = "Sinh code")]
    pub sync: bool,
    /// Sinh lại tại chỗ mock này từ nguồn của nó
    #[arg(long, value_name = "MOCK", help_heading = "Sinh code", conflicts_with_all = ["output", "name", "port", "mode", "sync"])]
    pub update: Option<String>,
    /// Ghi vào thư mục này thay vì mocks/ của workspace
    #[arg(long, value_name = "THƯ MỤC", help_heading = "Ghi ở đâu")]
    pub output: Option<PathBuf>,
    /// Ghi đè mock cùng tên, hoặc code đã sửa tay
    #[arg(long, help_heading = "Ghi ở đâu")]
    pub force: bool,
    /// Cho đọc file nguồn nằm ngoài workspace: nguồn của dataset, và nguồn ghi trong mock khi --update
    #[arg(long, help_heading = "Sinh code")]
    pub allow_outside_files: bool,
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum GenerateMode {
    Static,
    Stateful,
}

#[derive(Args, Debug)]
pub struct ListMocksArgs {
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct GetMockArgs {
    /// Tên, ID hoặc thư mục của mock
    #[arg(value_name = "MOCK", help_heading = "Đối số")]
    pub mock: String,
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct StopMockArgs {
    /// Tên, ID hoặc thư mục của mock
    #[arg(value_name = "MOCK", help_heading = "Đối số")]
    pub mock: String,
    /// Chờ mock tự dừng tối đa chừng này giây
    #[arg(long, value_name = "GIÂY", default_value = "15", hide_default_value = true, value_parser = at_least_one, help_heading = "Dừng")]
    pub timeout: u32,
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct DeleteMockArgs {
    /// Tên, ID hoặc thư mục của mock
    #[arg(value_name = "MOCK", help_heading = "Đối số")]
    pub mock: String,
    /// Không hỏi lại. Cần khi mock không vào được thùng rác của app
    #[arg(short = 'y', long, help_heading = "Xóa")]
    pub yes: bool,
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct MockLogArgs {
    /// Tên, ID hoặc thư mục của mock. Bỏ trống là mọi mock
    #[arg(value_name = "MOCK", help_heading = "Đối số")]
    pub mock: Option<String>,
    /// Chỉ method này
    #[arg(long, value_name = "METHOD", help_heading = "Lọc")]
    pub method: Option<String>,
    /// Chỉ mã này, ví dụ 404 hoặc 5xx
    #[arg(long, value_name = "MÃ", help_heading = "Lọc")]
    pub status: Option<String>,
    /// Chỉ đường dẫn khớp, ví dụ "/orders/*". * là chuỗi bất kỳ, ? là một ký tự
    #[arg(long, value_name = "MẪU", help_heading = "Lọc")]
    pub path: Option<String>,
    /// Từ lúc này: 30s, 5m, 2h, 7d hoặc giờ ISO
    #[arg(long, value_name = "LÚC", help_heading = "Lọc")]
    pub since: Option<String>,
    /// Tới lúc này
    #[arg(long, value_name = "LÚC", help_heading = "Lọc")]
    pub until: Option<String>,
    /// Số dòng nhiều nhất
    #[arg(long, value_name = "SỐ", default_value = "50", hide_default_value = true, value_parser = at_least_one, help_heading = "In kết quả")]
    pub limit: u32,
    /// Chờ và in tiếp các lời gọi mới
    #[arg(short = 'f', long, help_heading = "In kết quả")]
    pub follow: bool,
    /// Mỗi dòng một lời gọi dạng JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}
