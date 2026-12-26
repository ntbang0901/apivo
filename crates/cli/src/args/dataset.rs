//! Đối số của `s1post dataset`.

use std::path::PathBuf;

use clap::{Args, Subcommand};

use super::{HELP, values::pair};

#[derive(Subcommand, Debug)]
pub enum DatasetCommand {
    /// Tạo một dataset trống, trong workspace đang đứng hoặc ở FILE
    #[command(help_template = HELP, override_usage = "s1post dataset create [FILE] --name TÊN [TÙY CHỌN]")]
    Create(CreateDatasetArgs),
    /// Liệt kê dataset của một workspace
    #[command(help_template = HELP, override_usage = "s1post dataset list [THƯ MỤC] [TÙY CHỌN]")]
    List(ListDatasetsArgs),
    /// Xem nguồn, cột, số dòng và view
    #[command(help_template = HELP, override_usage = "s1post dataset get <DATASET> [TÙY CHỌN]")]
    Get(GetDatasetArgs),
    /// Xóa file dataset. File dữ liệu được giữ nguyên
    #[command(help_template = HELP, override_usage = "s1post dataset delete <DATASET> [-y]")]
    Delete(DeleteDatasetArgs),
    /// Thêm, xem, sửa và bớt nguồn dữ liệu
    #[command(help_template = HELP, override_usage = "s1post dataset source <LỆNH>", subcommand_help_heading = "Lệnh", arg_required_else_help = true)]
    Source {
        #[command(subcommand)]
        command: SourceCommand,
    },
    /// Xem, lưu, sửa, xóa và chạy view
    #[command(help_template = HELP, override_usage = "s1post dataset view <LỆNH>", subcommand_help_heading = "Lệnh", arg_required_else_help = true)]
    View {
        #[command(subcommand)]
        command: ViewCommand,
    },
    /// Chạy một câu SQL chỉ đọc
    #[command(help_template = HELP, override_usage = "s1post dataset query <DATASET> -q SQL [TÙY CHỌN]")]
    Query(QueryDatasetArgs),
}

#[derive(Args, Debug)]
pub struct CreateDatasetArgs {
    /// Ghi ra file này (.yaml) thay vì vào `datasets/` của workspace
    #[arg(value_name = "FILE", help_heading = "Đối số")]
    pub file: Option<PathBuf>,
    /// Tên dataset
    #[arg(long, value_name = "TÊN", help_heading = "Dataset")]
    pub name: String,
    /// Mô tả
    #[arg(long, value_name = "CHỮ", help_heading = "Dataset")]
    pub description: Option<String>,
    /// Ghi đè file dataset đã có, hoặc cho phép trùng tên
    #[arg(long, help_heading = "Dataset")]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct ListDatasetsArgs {
    /// Thư mục của workspace, mặc định là thư mục đang đứng
    #[arg(value_name = "THƯ MỤC", help_heading = "Đối số")]
    pub folder: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct GetDatasetArgs {
    /// File .yaml, hoặc ID hay tên trong workspace đang đứng
    #[arg(value_name = "DATASET", help_heading = "Đối số")]
    pub dataset: String,
    /// Không đọc file dữ liệu, chỉ kể những gì đã nạp sẵn
    #[arg(long, help_heading = "Dataset")]
    pub no_load: bool,
}

#[derive(Args, Debug)]
pub struct DeleteDatasetArgs {
    /// File .yaml, hoặc ID hay tên trong workspace đang đứng
    #[arg(value_name = "DATASET", help_heading = "Đối số")]
    pub dataset: String,
    /// Xóa luôn, không hỏi lại
    #[arg(short = 'y', long, help_heading = "Dataset")]
    pub yes: bool,
}

#[derive(Subcommand, Debug)]
pub enum SourceCommand {
    /// Thêm một file CSV, JSON hay bảng tính
    #[command(help_template = HELP, override_usage = "s1post dataset source add <DATASET> --file FILE [TÙY CHỌN]")]
    Add(AddSourceArgs),
    /// Liệt kê các nguồn
    #[command(help_template = HELP, override_usage = "s1post dataset source list <DATASET>")]
    List(OneDatasetArgs),
    /// Đổi tên, đổi file hay cách đọc của một nguồn
    #[command(help_template = HELP, override_usage = "s1post dataset source update <DATASET> <NGUỒN> [TÙY CHỌN]")]
    Update(UpdateSourceArgs),
    /// Bớt một nguồn. File dữ liệu được giữ nguyên
    #[command(help_template = HELP, override_usage = "s1post dataset source remove <DATASET> <NGUỒN>")]
    Remove(SourceArgs),
}

#[derive(Args, Debug)]
pub struct OneDatasetArgs {
    /// File .yaml, hoặc ID hay tên trong workspace đang đứng
    #[arg(value_name = "DATASET", help_heading = "Đối số")]
    pub dataset: String,
}

#[derive(Args, Debug)]
pub struct SourceArgs {
    /// File .yaml, hoặc ID hay tên trong workspace đang đứng
    #[arg(value_name = "DATASET", help_heading = "Đối số")]
    pub dataset: String,
    /// Tên hoặc ID của nguồn
    #[arg(value_name = "NGUỒN", help_heading = "Đối số")]
    pub source: String,
}

#[derive(Args, Debug)]
pub struct ReadArgs {
    /// Dấu ngăn cột của CSV, ví dụ ";" hay "tab"
    #[arg(long, value_name = "KÝ TỰ", help_heading = "Cách đọc")]
    pub delimiter: Option<String>,
    /// Bảng mã của CSV, ví dụ windows-1258
    #[arg(long, value_name = "TÊN", help_heading = "Cách đọc")]
    pub encoding: Option<String>,
    /// Dòng đầu của CSV đã là dữ liệu
    #[arg(long, help_heading = "Cách đọc")]
    pub no_header: bool,
    /// JSONPath tới mảng chứa các dòng, ví dụ $.data.items
    #[arg(long, value_name = "ĐƯỜNG", help_heading = "Cách đọc")]
    pub rows_path: Option<String>,
    /// Tên sheet của bảng tính, mặc định là sheet đầu
    #[arg(long, value_name = "TÊN", help_heading = "Cách đọc")]
    pub sheet: Option<String>,
}

#[derive(Args, Debug)]
pub struct AddSourceArgs {
    /// File .yaml, hoặc ID hay tên trong workspace đang đứng
    #[arg(value_name = "DATASET", help_heading = "Đối số")]
    pub dataset: String,
    /// File dữ liệu. File ngoài workspace được chép vào `datasets/files`
    #[arg(long, value_name = "FILE", help_heading = "Nguồn")]
    pub file: PathBuf,
    /// Tên bảng trong SQL, mặc định theo tên file
    #[arg(long, value_name = "TÊN", help_heading = "Nguồn")]
    pub name: Option<String>,
    /// Không chép, chỉ ghi đường dẫn tới file đang có
    #[arg(long, help_heading = "Nguồn")]
    pub ref_only: bool,
    #[command(flatten)]
    pub read: ReadArgs,
}

#[derive(Args, Debug)]
pub struct UpdateSourceArgs {
    #[command(flatten)]
    pub which: SourceArgs,
    /// Đổi tên bảng, các view đang dùng được sửa theo
    #[arg(long, value_name = "TÊN", help_heading = "Nguồn")]
    pub name: Option<String>,
    /// Đổi sang file khác
    #[arg(long, value_name = "FILE", help_heading = "Nguồn")]
    pub file: Option<PathBuf>,
    /// Đi với --file: không chép, chỉ ghi đường dẫn
    #[arg(long, requires = "file", help_heading = "Nguồn")]
    pub ref_only: bool,
    /// Dòng đầu của CSV là tên cột
    #[arg(long, conflicts_with = "no_header", help_heading = "Cách đọc")]
    pub header: bool,
    #[command(flatten)]
    pub read: ReadArgs,
}

#[derive(Subcommand, Debug)]
pub enum ViewCommand {
    /// Liệt kê các view
    #[command(help_template = HELP, override_usage = "s1post dataset view list <DATASET>")]
    List(OneDatasetArgs),
    /// Lưu một câu SQL thành view
    #[command(help_template = HELP, override_usage = "s1post dataset view create <DATASET> --name TÊN --query SQL")]
    Create(CreateViewArgs),
    /// Đổi tên hay câu SQL của một view
    #[command(help_template = HELP, override_usage = "s1post dataset view update <DATASET> <VIEW> [TÙY CHỌN]")]
    Update(UpdateViewArgs),
    /// Xóa một view, câu của nó được in ra
    #[command(help_template = HELP, override_usage = "s1post dataset view delete <DATASET> <VIEW>")]
    Delete(ViewArgs),
    /// Chạy một view
    #[command(help_template = HELP, override_usage = "s1post dataset view run <DATASET> <VIEW> [-p GIÁ TRỊ]...")]
    Run(RunViewArgs),
}

#[derive(Args, Debug)]
pub struct ViewArgs {
    /// File .yaml, hoặc ID hay tên trong workspace đang đứng
    #[arg(value_name = "DATASET", help_heading = "Đối số")]
    pub dataset: String,
    /// Tên hoặc ID của view
    #[arg(value_name = "VIEW", help_heading = "Đối số")]
    pub view: String,
}

#[derive(Args, Debug)]
pub struct CreateViewArgs {
    /// File .yaml, hoặc ID hay tên trong workspace đang đứng
    #[arg(value_name = "DATASET", help_heading = "Đối số")]
    pub dataset: String,
    /// Tên view, thay cho --name
    #[arg(
        value_name = "VIEW",
        required_unless_present = "name",
        help_heading = "Đối số"
    )]
    pub view: Option<String>,
    /// Tên view
    #[arg(
        long,
        value_name = "TÊN",
        conflicts_with = "view",
        help_heading = "View"
    )]
    pub name: Option<String>,
    /// Câu SQL
    #[arg(
        short = 'q',
        long,
        value_name = "SQL",
        allow_hyphen_values = true,
        help_heading = "View"
    )]
    pub query: String,
    /// Lưu mà không thử câu với dữ liệu
    #[arg(long, help_heading = "View")]
    pub no_validate: bool,
}

#[derive(Args, Debug)]
pub struct UpdateViewArgs {
    #[command(flatten)]
    pub which: ViewArgs,
    /// Tên mới
    #[arg(long, value_name = "TÊN", help_heading = "View")]
    pub name: Option<String>,
    /// Câu SQL mới
    #[arg(
        short = 'q',
        long,
        value_name = "SQL",
        allow_hyphen_values = true,
        help_heading = "View"
    )]
    pub query: Option<String>,
    /// Lưu mà không thử câu với dữ liệu
    #[arg(long, help_heading = "View")]
    pub no_validate: bool,
}

/// Giá trị cho một câu SQL.
#[derive(Args, Debug)]
pub struct ParamArgs {
    /// Giá trị cho dấu ? trong câu, theo thứ tự. Dùng được nhiều lần
    #[arg(
        short = 'p',
        long = "param",
        value_name = "GIÁ TRỊ",
        allow_hyphen_values = true,
        help_heading = "Giá trị"
    )]
    pub params: Vec<String>,
    /// File environment cho {{biến}}. Dùng nhiều lần thì file sau đè file trước
    #[arg(short = 'e', long, value_name = "FILE", help_heading = "Giá trị")]
    pub environment: Vec<PathBuf>,
    /// Đặt một biến cho {{biến}}. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", value_parser = pair, help_heading = "Giá trị")]
    pub env_var: Vec<(String, String)>,
}

#[derive(Args, Debug)]
pub struct RunViewArgs {
    #[command(flatten)]
    pub which: ViewArgs,
    #[command(flatten)]
    pub values: ParamArgs,
}

#[derive(Args, Debug)]
pub struct QueryDatasetArgs {
    /// File .yaml, hoặc ID hay tên trong workspace đang đứng
    #[arg(value_name = "DATASET", help_heading = "Đối số")]
    pub dataset: String,
    /// Câu SQL, tên bảng là tên nguồn
    #[arg(
        short = 'q',
        long,
        value_name = "SQL",
        allow_hyphen_values = true,
        help_heading = "Câu hỏi"
    )]
    pub query: String,
    #[command(flatten)]
    pub values: ParamArgs,
}
