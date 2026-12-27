//! Cờ của `collection`, `folder`, `request` và `example`.

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use super::HELP;

const MIGRATE_EXAMPLES: &str = "\
Ví dụ:
  s1post collection migrate cua-hang.postman_collection.json -o api/
  s1post collection migrate cu-v1.json -o . --skip-secrets";

pub(super) const COLLECTION_EXAMPLES: &str = "\
Ví dụ:
  s1post collection list
  s1post collection create 'Cửa hàng' --description 'API bán hàng'
  s1post collection get 'Cửa hàng' --json
  s1post collection update 'Cửa hàng' --auth bearer --bearer '{{token}}'
  s1post collection delete 'Cửa hàng' --yes";

const REQUEST_CREATE_EXAMPLES: &str = "\
Ví dụ:
  s1post request create 'Cửa hàng/Đơn' 'Tạo đơn' --url '{{base}}/don' --body '{\"so\": 1}'";

const REQUEST_UPDATE_EXAMPLES: &str = "\
Ví dụ:
  s1post request update 'Cửa hàng/Đơn/Xem' --method POST --header 'Accept: application/json'
  s1post request update 'Cửa hàng/Đơn/Xem' --body @don.json --script-after @kiem.js
  s1post request update Xem --auth bearer --bearer '{{token}}' --description @mo-ta.md";

pub(super) const FOLDER_EXAMPLES: &str = "\
Ví dụ:
  s1post folder create 'Cửa hàng' 'Đơn hàng'
  s1post folder update 'Cửa hàng/Đơn hàng' --name Đơn
  s1post folder delete 'Cửa hàng/Đơn' --yes";

pub(super) const REQUEST_EXAMPLES: &str = "\
Phần tử được chỉ bằng đường dẫn file, đường dẫn tên như 'Cửa hàng/Đơn/Xem', hoặc ID.

Ví dụ:
  s1post request list 'Cửa hàng'
  s1post request create 'Cửa hàng/Đơn' Xem --url '{{base}}/don/:id' --path-param id=1
  s1post request update 'Cửa hàng/Đơn/Xem' --method POST --header 'Accept: application/json' --body @don.json
  cat script.js | s1post request update Xem --script-after -";

pub(super) const EXAMPLE_EXAMPLES: &str = "\
Ví dụ:
  s1post example list 'Cửa hàng/Đơn/Xem'
  s1post example create 'Cửa hàng/Đơn/Xem' 'Không thấy' --status 404 --body '{\"error\":\"không thấy\"}'
  s1post example delete 'Cửa hàng/Đơn/Xem/Không thấy' --yes";

#[derive(Subcommand, Debug)]
pub enum CollectionCommand {
    /// Đổi một file collection (Postman v1, v2.0, v2.1 hay định dạng khác) thành thư mục file YAML
    #[command(help_template = HELP, override_usage = "s1post collection migrate <FILE> -o <THƯ MỤC>", after_help = MIGRATE_EXAMPLES)]
    Migrate {
        /// File, thư mục, địa chỉ web, hoặc - để đọc stdin
        #[arg(value_name = "FILE", help_heading = "Đối số")]
        source: String,
        /// Thư mục workspace sẽ chứa nó: trống hay chưa có thì dựng mới, đã là workspace thì nhập vào
        #[arg(short = 'o', long, value_name = "THƯ MỤC", help_heading = "Ghi ra")]
        output: PathBuf,
        /// Máy không có kho bí mật thì vẫn đổi, bỏ giá trị bí mật lại
        #[arg(long, help_heading = "Ghi ra")]
        skip_secrets: bool,
    },
    /// Liệt kê collection
    #[command(help_template = HELP, override_usage = "s1post collection list [TÙY CHỌN]")]
    List {
        /// Chỉ collection có tên chứa chữ này
        #[arg(short, long, value_name = "CHỮ", help_heading = "Lọc")]
        filter: Option<String>,
    },
    /// Xem một collection và mọi thứ bên trong
    #[command(help_template = HELP, override_usage = "s1post collection get <COLLECTION>")]
    Get {
        /// Tên, ID hoặc thư mục của collection
        #[arg(value_name = "COLLECTION", help_heading = "Đối số")]
        item: String,
    },
    /// Tạo collection mới
    #[command(help_template = HELP, override_usage = "s1post collection create <TÊN> [TÙY CHỌN]", visible_aliases = ["new", "add"])]
    Create {
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        /// Đã có collection cùng tên thì chuyển bản cũ vào thùng rác rồi tạo bản mới
        #[arg(long, help_heading = "Nội dung")]
        force: bool,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Chấm collection sẵn sàng cho AI agent tới đâu, kèm chỗ cần sửa
    #[command(help_template = HELP, override_usage = "s1post collection score <COLLECTION> [TÙY CHỌN]")]
    Score {
        /// Tên, ID hoặc thư mục của collection
        #[arg(value_name = "COLLECTION", help_heading = "Đối số")]
        item: String,
        /// Điểm thấp hơn mức này thì mã thoát 1
        #[arg(long, value_name = "ĐIỂM", value_parser = clap::value_parser!(u8).range(0..=100), help_heading = "Chấm")]
        min_score: Option<u8>,
        /// Ghi thêm báo cáo HTML vào file này
        #[arg(long, value_name = "FILE", help_heading = "Chấm")]
        export: Option<PathBuf>,
    },
    /// Sửa tên, mô tả, xác thực hay script của collection
    #[command(help_template = HELP, override_usage = "s1post collection update <COLLECTION> [TÙY CHỌN]", args_override_self = true)]
    Update {
        /// Tên, ID hoặc thư mục của collection
        #[arg(value_name = "COLLECTION", help_heading = "Đối số")]
        item: String,
        /// Tên mới
        #[arg(
            long,
            visible_alias = "rename",
            value_name = "TÊN",
            help_heading = "Nội dung"
        )]
        name: Option<String>,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Xóa collection. File vào thùng rác của app
    #[command(help_template = HELP, override_usage = "s1post collection delete <COLLECTION> [--yes]", visible_alias = "rm")]
    Delete {
        /// Tên, ID hoặc thư mục của collection
        #[arg(value_name = "COLLECTION", help_heading = "Đối số")]
        item: String,
    },
}

impl CollectionCommand {
    /// Có thể ghi vào workspace.
    pub fn edits(&self) -> bool {
        !matches!(
            self,
            Self::List { .. } | Self::Get { .. } | Self::Score { .. }
        )
    }
}

#[derive(Subcommand, Debug)]
pub enum FolderCommand {
    /// Liệt kê folder, trong cả workspace hoặc trong một collection hay folder
    #[command(help_template = HELP, override_usage = "s1post folder list [NƠI]")]
    List {
        /// Collection hay folder
        #[arg(value_name = "NƠI", help_heading = "Đối số")]
        place: Option<String>,
    },
    /// Xem một folder và mọi thứ bên trong
    #[command(help_template = HELP, override_usage = "s1post folder get <FOLDER>")]
    Get {
        /// Tên, ID hoặc thư mục của folder
        #[arg(value_name = "FOLDER", help_heading = "Đối số")]
        item: String,
    },
    /// Tạo folder trong một collection hay folder
    #[command(help_template = HELP, override_usage = "s1post folder create <NƠI> <TÊN> [TÙY CHỌN]", visible_alias = "add")]
    Create {
        /// Collection hay folder sẽ chứa nó
        #[arg(value_name = "NƠI", help_heading = "Đối số")]
        place: String,
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Sửa tên, mô tả, xác thực hay script của folder
    #[command(help_template = HELP, override_usage = "s1post folder update <FOLDER> [TÙY CHỌN]", args_override_self = true)]
    Update {
        /// Tên, ID hoặc thư mục của folder
        #[arg(value_name = "FOLDER", help_heading = "Đối số")]
        item: String,
        /// Tên mới
        #[arg(
            long,
            visible_alias = "rename",
            value_name = "TÊN",
            help_heading = "Nội dung"
        )]
        name: Option<String>,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Xóa folder. File vào thùng rác của app
    #[command(help_template = HELP, override_usage = "s1post folder delete <FOLDER> [--yes]", visible_alias = "rm")]
    Delete {
        /// Tên, ID hoặc thư mục của folder
        #[arg(value_name = "FOLDER", help_heading = "Đối số")]
        item: String,
    },
}

impl FolderCommand {
    /// Có thể ghi vào workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::List { .. } | Self::Get { .. })
    }
}

#[derive(Subcommand, Debug)]
pub enum RequestCommand {
    /// Liệt kê request, trong cả workspace hoặc trong một collection hay folder
    #[command(help_template = HELP, override_usage = "s1post request list [NƠI] [TÙY CHỌN]")]
    List {
        /// Collection hay folder
        #[arg(value_name = "NƠI", help_heading = "Đối số")]
        place: Option<String>,
        /// Chỉ request dùng method này
        #[arg(long, value_name = "METHOD", help_heading = "Lọc")]
        method: Option<String>,
    },
    /// Xem một request
    #[command(help_template = HELP, override_usage = "s1post request get <REQUEST> [TÙY CHỌN]")]
    Get {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        item: String,
        /// Hiện cả giá trị trông như bí mật
        #[arg(long, help_heading = "In kết quả")]
        show_secrets: bool,
    },
    /// Tạo request trong một collection hay folder
    #[command(help_template = HELP, override_usage = "s1post request create <NƠI> <TÊN> [TÙY CHỌN]", visible_alias = "add", args_override_self = true, after_help = REQUEST_CREATE_EXAMPLES)]
    Create {
        /// Collection hay folder sẽ chứa nó
        #[arg(value_name = "NƠI", help_heading = "Đối số")]
        place: String,
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        /// Loại mục: http (mặc định), graphql, websocket
        #[arg(
            long = "type",
            value_name = "LOẠI",
            help_heading = "Gửi gì",
            hide_possible_values = true
        )]
        kind: Option<ItemType>,
        #[command(flatten)]
        change: Box<RequestChange>,
    },
    /// Sửa request, nhiều thay đổi ghi một lần
    #[command(help_template = HELP, override_usage = "s1post request update <REQUEST> [TÙY CHỌN]", args_override_self = true, after_help = REQUEST_UPDATE_EXAMPLES)]
    Update {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        item: String,
        /// Tên mới
        #[arg(
            long,
            visible_alias = "rename",
            value_name = "TÊN",
            help_heading = "Nội dung"
        )]
        name: Option<String>,
        #[command(flatten)]
        change: Box<RequestChange>,
    },
    /// Xóa request. File vào thùng rác của app
    #[command(help_template = HELP, override_usage = "s1post request delete <REQUEST> [--yes]", visible_alias = "rm")]
    Delete {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        item: String,
    },
}

impl RequestCommand {
    /// Có thể ghi vào workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::List { .. } | Self::Get { .. })
    }
}

/// Phần xác thực và script, chung cho collection, folder và request.
#[derive(Args, Debug, Default)]
pub struct SharedChange {
    /// Ghi chú dạng Markdown. @file đọc từ file, - đọc từ stdin
    #[arg(long, value_name = "CHỮ", help_heading = "Nội dung")]
    pub description: Option<String>,
    /// Nhãn, thay mọi nhãn đang có. Dùng được nhiều lần, "--tag ''" bỏ hết
    #[arg(long, value_name = "NHÃN", help_heading = "Nội dung")]
    pub tag: Vec<String>,
    /// Kiểu xác thực như bearer, basic, apikey. "none" là không xác thực, "inherit" lấy của cấp chứa
    #[arg(long, value_name = "KIỂU", help_heading = "Xác thực")]
    pub auth: Option<String>,
    /// Tham số của kiểu xác thực, đặt tên như Postman. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Xác thực")]
    pub auth_param: Vec<String>,
    /// Basic: tên đăng nhập, và mật khẩu dạng {{biến}}
    #[arg(long, value_name = "TÊN:MẬT KHẨU", help_heading = "Xác thực")]
    pub user: Option<String>,
    /// Bearer: token dạng {{biến}}
    #[arg(long, value_name = "TOKEN", help_heading = "Xác thực")]
    pub bearer: Option<String>,
    /// Script chạy trước khi gửi. @file đọc từ file, - đọc từ stdin, chữ trống là bỏ
    #[arg(long, value_name = "SCRIPT", help_heading = "Script")]
    pub script_before: Option<String>,
    /// Script chạy sau khi nhận response
    #[arg(long, value_name = "SCRIPT", help_heading = "Script")]
    pub script_after: Option<String>,
}

#[derive(Args, Debug, Default)]
pub struct RequestChange {
    /// Địa chỉ. Có phần sau dấu ? thì thay cả các query param, không thì giữ nguyên chúng
    #[arg(long, value_name = "URL", help_heading = "Gửi gì")]
    pub url: Option<String>,
    /// Method
    #[arg(short = 'X', long, value_name = "METHOD", help_heading = "Gửi gì")]
    pub method: Option<String>,
    /// Đặt header, thay header cùng tên. Dùng được nhiều lần, một tên ghi hai lần là hai dòng
    #[arg(
        short = 'H',
        long,
        value_name = "TÊN: GIÁ TRỊ",
        help_heading = "Gửi gì"
    )]
    pub header: Vec<String>,
    /// Bỏ header. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN", help_heading = "Gửi gì")]
    pub remove_header: Vec<String>,
    /// Đặt query param, thay param cùng tên. Dùng được nhiều lần, một tên ghi hai lần là hai dòng
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Gửi gì")]
    pub param: Vec<String>,
    /// Bỏ query param. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN", help_heading = "Gửi gì")]
    pub remove_param: Vec<String>,
    /// Bỏ mọi query param đang có
    #[arg(long, help_heading = "Gửi gì", conflicts_with_all = ["param", "remove_param"])]
    pub clear_params: bool,
    /// Giá trị cho đoạn :tên trong URL. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Gửi gì")]
    pub path_param: Vec<String>,
    /// Body. @file đọc nội dung file, - đọc từ stdin. Với GraphQL là câu query
    #[arg(
        short = 'd',
        long,
        value_name = "BODY",
        help_heading = "Body",
        conflicts_with = "form"
    )]
    pub body: Option<String>,
    /// Loại body: none, json, xml, html, javascript, text, form, multipart, file, graphql. Với file
    /// thì --body là đường dẫn
    #[arg(
        long,
        value_name = "LOẠI",
        help_heading = "Body",
        hide_possible_values = true
    )]
    pub body_type: Option<BodyType>,
    /// Biến của câu GraphQL, dạng JSON. @file đọc từ file, - đọc từ stdin
    #[arg(long, value_name = "JSON", help_heading = "Body")]
    pub variables: Option<String>,
    /// Thao tác GraphQL sẽ gửi khi câu query có nhiều thao tác. Chữ trống là bỏ
    #[arg(long, value_name = "TÊN", help_heading = "Body")]
    pub operation_name: Option<String>,
    /// Một ô của form, tên=giá trị hoặc tên=@đường-dẫn-file. Dùng được nhiều lần
    #[arg(short = 'F', long, value_name = "Ô", help_heading = "Body")]
    pub form: Vec<String>,
    #[command(flatten)]
    pub shared: SharedChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ItemType {
    Http,
    Graphql,
    Websocket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum BodyType {
    None,
    Json,
    Xml,
    Html,
    Javascript,
    Text,
    #[value(alias = "urlencoded")]
    Form,
    #[value(alias = "formdata")]
    Multipart,
    File,
    Graphql,
}

#[derive(Subcommand, Debug)]
pub enum ExampleCommand {
    /// Liệt kê ví dụ của một request
    #[command(help_template = HELP, override_usage = "s1post example list <REQUEST>")]
    List {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        request: String,
    },
    /// Xem một ví dụ
    #[command(help_template = HELP, override_usage = "s1post example get <REQUEST/VÍ DỤ|ID>")]
    Get {
        /// Đường dẫn tên của request rồi tên ví dụ, hoặc ID của ví dụ
        #[arg(value_name = "VÍ DỤ", help_heading = "Đối số")]
        item: String,
        /// Hiện cả giá trị trông như bí mật
        #[arg(long, help_heading = "In kết quả")]
        show_secrets: bool,
    },
    /// Thêm ví dụ cho một request
    #[command(help_template = HELP, override_usage = "s1post example create <REQUEST> <TÊN> [TÙY CHỌN]", visible_alias = "add", args_override_self = true)]
    Create {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        request: String,
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        #[command(flatten)]
        change: ExampleChange,
    },
    /// Sửa ví dụ
    #[command(help_template = HELP, override_usage = "s1post example update <REQUEST/VÍ DỤ|ID> [TÙY CHỌN]", args_override_self = true)]
    Update {
        /// Đường dẫn tên của request rồi tên ví dụ, hoặc ID của ví dụ
        #[arg(value_name = "VÍ DỤ", help_heading = "Đối số")]
        item: String,
        /// Tên mới
        #[arg(
            long,
            visible_alias = "rename",
            value_name = "TÊN",
            help_heading = "Ví dụ"
        )]
        name: Option<String>,
        #[command(flatten)]
        change: ExampleChange,
    },
    /// Xóa ví dụ khỏi request
    #[command(help_template = HELP, override_usage = "s1post example delete <REQUEST/VÍ DỤ|ID> [--yes]", visible_alias = "rm")]
    Delete {
        /// Đường dẫn tên của request rồi tên ví dụ, hoặc ID của ví dụ
        #[arg(value_name = "VÍ DỤ", help_heading = "Đối số")]
        item: String,
    },
}

impl ExampleCommand {
    /// Có thể ghi vào workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::List { .. } | Self::Get { .. })
    }
}

#[derive(Args, Debug, Default)]
pub struct ExampleChange {
    /// Mã trạng thái của response
    #[arg(
        long,
        visible_alias = "status-code",
        value_name = "MÃ",
        value_parser = clap::value_parser!(u16).range(100..=599),
        help_heading = "Ví dụ"
    )]
    pub status: Option<u16>,
    /// Đặt header của response. Dùng được nhiều lần
    #[arg(
        short = 'H',
        long,
        visible_alias = "headers",
        value_name = "TÊN: GIÁ TRỊ",
        help_heading = "Ví dụ"
    )]
    pub header: Vec<String>,
    /// Body của response. @file đọc từ file, - đọc từ stdin
    #[arg(short = 'd', long, value_name = "BODY", help_heading = "Ví dụ")]
    pub body: Option<String>,
    /// Chữ đi cùng mã trạng thái. Bỏ trống là chữ chuẩn của mã đó
    #[arg(long, value_name = "CHỮ", help_heading = "Ví dụ")]
    pub status_text: Option<String>,
    /// Địa chỉ trong phần request của ví dụ. Request đã lưu không đổi
    #[arg(long, value_name = "URL", help_heading = "Request của ví dụ")]
    pub url: Option<String>,
    /// Method trong phần request của ví dụ
    #[arg(
        short = 'X',
        long,
        value_name = "METHOD",
        help_heading = "Request của ví dụ"
    )]
    pub method: Option<String>,
    /// Đặt header gửi đi. Dùng được nhiều lần
    #[arg(
        long,
        visible_alias = "request-headers",
        value_name = "TÊN: GIÁ TRỊ",
        help_heading = "Request của ví dụ"
    )]
    pub request_header: Vec<String>,
    /// Đặt query param. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Request của ví dụ")]
    pub request_param: Vec<String>,
    /// Body gửi đi. @file đọc từ file, - đọc từ stdin
    #[arg(long, value_name = "BODY", help_heading = "Request của ví dụ")]
    pub request_body: Option<String>,
    /// Chép request đang có vào ví dụ, thay phần request đã lưu
    #[arg(long, help_heading = "Ví dụ", conflicts_with = "clear_request")]
    pub copy_request: bool,
    /// Bỏ phần request của ví dụ
    #[arg(
        long,
        help_heading = "Ví dụ",
        conflicts_with_all = ["url", "method", "request_header", "request_param", "request_body"]
    )]
    pub clear_request: bool,
}
