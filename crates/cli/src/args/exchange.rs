//! Cờ của lệnh nhập, xuất và đổi định dạng.

use std::path::PathBuf;

use clap::Args;

use super::Common;

#[derive(Args, Debug)]
pub struct ImportArgs {
    /// File, thư mục, file nén, địa chỉ web, địa chỉ repo Git, hoặc - để đọc stdin
    #[arg(value_name = "NGUỒN", required = true, help_heading = "Đối số")]
    pub sources: Vec<String>,
    /// Đặt những gì nhập được vào collection hay folder này
    #[arg(long, value_name = "NƠI", help_heading = "Nhập thế nào")]
    pub into: Option<String>,
    /// Tên cho thứ được nhập, khi nguồn chỉ cho đúng một thứ
    #[arg(
        long,
        value_name = "TÊN",
        help_heading = "Nhập thế nào",
        conflicts_with = "replace"
    )]
    pub name: Option<String>,
    /// Đọc theo định dạng này thay vì tự nhận, ví dụ openapi, postman, curl
    #[arg(long, value_name = "ĐỊNH DẠNG", help_heading = "Nhập thế nào")]
    pub format: Option<String>,
    /// Lựa chọn của định dạng. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Nhập thế nào")]
    pub option: Vec<String>,
    /// Thay collection và environment đang có cùng ID hay cùng tên, thay vì tạo bản nữa. Bản cũ vào
    /// thùng rác
    #[arg(long, help_heading = "Nhập thế nào", conflicts_with = "into")]
    pub replace: bool,
    /// Máy không có kho bí mật thì vẫn nhập, bỏ giá trị bí mật lại
    #[arg(long, help_heading = "Nhập thế nào")]
    pub skip_secrets: bool,
    /// Chỉ cho xem sẽ nhập gì, chưa ghi
    #[arg(long, help_heading = "Nhập thế nào")]
    pub dry_run: bool,
    /// Mã thoát 1 khi có ghi chú, hoặc có file không đọc được
    #[arg(long, help_heading = "In kết quả")]
    pub strict: bool,
    /// Không kiểm tra chứng chỉ khi tải từ địa chỉ web
    #[arg(short = 'k', long, help_heading = "Mạng")]
    pub insecure: bool,
    /// File PEM chứa CA cần tin thêm khi tải từ địa chỉ web
    #[arg(long, value_name = "FILE", help_heading = "Mạng")]
    pub ssl_extra_ca_certs: Vec<PathBuf>,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// Collection, folder, request, environment, hoặc "globals". Bỏ trống là cả workspace
    #[arg(value_name = "CHỖ", help_heading = "Đối số")]
    pub places: Vec<String>,
    /// Định dạng: postman, postman-dump, s1post, http
    #[arg(
        long,
        value_name = "ĐỊNH DẠNG",
        default_value = "postman",
        help_heading = "Xuất thế nào"
    )]
    pub format: String,
    /// Ghi giá trị riêng của máy này thay cho giá trị chung. Biến bí mật không bao giờ được ghi
    #[arg(long, help_heading = "Xuất thế nào")]
    pub local_values: bool,
    #[command(flatten)]
    pub out: OutputArgs,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Args, Debug)]
pub struct ConvertArgs {
    /// File, thư mục, file nén, địa chỉ web, hoặc - để đọc stdin
    #[arg(value_name = "NGUỒN", required = true, help_heading = "Đối số")]
    pub sources: Vec<String>,
    /// Định dạng muốn có: postman, postman-dump, s1post, http
    #[arg(
        long,
        value_name = "ĐỊNH DẠNG",
        default_value = "postman",
        help_heading = "Đổi thế nào"
    )]
    pub to: String,
    /// Đọc theo định dạng này thay vì tự nhận
    #[arg(long, value_name = "ĐỊNH DẠNG", help_heading = "Đổi thế nào")]
    pub format: Option<String>,
    #[command(flatten)]
    pub out: OutputArgs,
    #[command(flatten)]
    pub common: Common,
}

/// Ghi kết quả của `export` và `convert` ra đâu, và thế nào.
#[derive(Args, Debug)]
pub struct OutputArgs {
    /// File sẽ ghi, hoặc thư mục khi có nhiều file. Với s1post, tên có đuôi .zip là một file ZIP, còn
    /// lại là thư mục. Bỏ trống thì in ra stdout
    #[arg(short = 'o', long, value_name = "FILE", help_heading = "Ghi ra")]
    pub output: Option<PathBuf>,
    /// Gộp mọi file vào một file ZIP
    #[arg(long, help_heading = "Ghi ra", requires = "output")]
    pub zip: bool,
    /// Thay file đang có
    #[arg(short = 'f', long, help_heading = "Ghi ra")]
    pub force: bool,
    /// Lựa chọn của định dạng muốn có. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Ghi ra")]
    pub option: Vec<String>,
}

pub(super) const EXPORT_EXAMPLES: &str = "\
Ví dụ:
  s1post export 'Cửa hàng' -o cua-hang.postman_collection.json
  s1post export 'Cửa hàng/Đơn' Staging --format postman -o ra/
  s1post export --format s1post -o sao-luu.zip";

pub(super) const CONVERT_EXAMPLES: &str = "\
Không cần workspace.

Ví dụ:
  s1post convert openapi.yaml -o api.postman_collection.json
  s1post convert cu.postman_v1.json --to postman -o moi.json
  s1post convert cua-hang.postman_collection.json --to s1post -o cua-hang/";

pub(super) const IMPORT_EXAMPLES: &str = "\
Đọc được: Postman (v1, v2, environment, data dump), OpenAPI, Swagger, RAML, WSDL, WADL, cURL, HAR,
Insomnia, Bruno, JMeter, SoapUI, Hoppscotch, Thunder Client, file .http, file .env.

Ví dụ:
  s1post import shop.postman_collection.json
  s1post import openapi.yaml --into 'Cửa hàng'
  pbpaste | s1post import - --format curl
  s1post import ./bruno-collection --dry-run --json";
