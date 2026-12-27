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
    /// Đọc theo định dạng này thay vì tự nhận, ví dụ openapi, postman, curl
    #[arg(long, value_name = "ĐỊNH DẠNG", help_heading = "Nhập thế nào")]
    pub format: Option<String>,
    /// Lựa chọn của định dạng. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Nhập thế nào")]
    pub option: Vec<String>,
    /// Thay collection và environment trùng tên, thay vì tạo bản sao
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

pub(super) const IMPORT_EXAMPLES: &str = "\
Đọc được: Postman (v1, v2, environment, data dump), OpenAPI, Swagger, RAML, WSDL, WADL, cURL, HAR,
Insomnia, Bruno, JMeter, SoapUI, Hoppscotch, Thunder Client, file .http, file .env.

Ví dụ:
  s1post import shop.postman_collection.json
  s1post import openapi.yaml --into 'Cửa hàng'
  pbpaste | s1post import - --format curl
  s1post import ./bruno-collection --dry-run --json";
