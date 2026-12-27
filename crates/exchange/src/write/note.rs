//! Những câu nói về thứ không đi theo file, hoặc đi theo cách khác. Giao diện dựng câu từ mã và các chỗ
//! điền để nói được cả tiếng Anh; `text` là câu tiếng Việt cho nơi không có giao diện.

use s1post_core::APP_NAME;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum OmissionNote {
    /// Cả mục bị bỏ ra, `kind` là tên loại như người dùng đọc.
    ItemNotWritten {
        kind: String,
    },
    Broken {
        path: String,
        why: String,
    },
    InheritsFrom {
        base: String,
    },
    EnvironmentLook,
    EnvironmentDescription,
    Status {
        status: String,
    },
    SavedRuns {
        names: String,
    },
    AttachedEnvironments,
    SharedHeaders,
    OwnProxy,
    /// Chuyện của cả workspace, không thuộc phần tử nào.
    HeaderPresets {
        names: String,
    },
    Tags {
        names: String,
    },
    UnknownKeys {
        names: String,
    },
    OwnSyntax {
        names: String,
    },
    VaultInText {
        names: String,
    },
    VaultPointers {
        names: String,
    },
    /// Kiểu xác thực mà Postman không chạy được, `reason` là câu tiếng Việt về nó.
    PostmanAuth {
        kind: String,
        reason: String,
    },
    Link,
    LinkOutside,
    SavedBodies {
        count: u32,
    },
    Baseline,
    /// Chọn bộ xử lý URL cũ: Postman không ghi lựa chọn này vào file.
    OldUrlRules,
    Attachment {
        path: String,
    },
    AuthNotWritten {
        kind: String,
    },
    AwsNeedsVsCode,
    RestClientSkipsEnvFiles,
    RequestScripts,
    SharedScripts,
    /// Bảng kiểm tra của request, và của collection hay folder.
    RequestChecks,
    SharedChecks,
    ReaderMayNotKnow {
        names: String,
    },
    ExamplesNotWritten,
    BodyMarks,
    /// File nằm sẵn trong collection mà không phải là chữ.
    BinaryPart {
        name: String,
    },
    /// Xác thực bằng một request nằm ngoài những gì được xuất.
    LoginOutside,
    EnvironmentsOutside,
    /// File định nghĩa gRPC nằm trong workspace, không nằm trong file xuất.
    ProtoFiles {
        names: String,
    },
}

impl OmissionNote {
    pub fn text(&self) -> String {
        match self {
            Self::ItemNotWritten { kind } => {
                format!("đây là {kind}, định dạng này không chứa được nên bị bỏ ra")
            }
            Self::Broken { path, why } => {
                format!("file đang có lỗi nên không nằm trong file xuất: {path} ({why})")
            }
            Self::InheritsFrom { base } => format!(
                "lấy biến từ “{base}”: file đã gộp đủ biến, nhưng sau này sửa “{base}” thì không đổi theo"
            ),
            Self::EnvironmentLook => "màu và đánh dấu môi trường thật không đi theo".into(),
            Self::EnvironmentDescription => "mô tả của môi trường không đi theo".into(),
            Self::Status { status } => format!("trạng thái “{status}” không đi theo"),
            Self::SavedRuns { names } => format!("cách chạy đã lưu không đi theo: {names}"),
            Self::AttachedEnvironments => {
                "danh sách môi trường đi kèm không đi theo, sang app kia phải tự chọn môi trường"
                    .into()
            }
            Self::SharedHeaders => {
                "header đặt chung ở đây được ghi thẳng vào từng request bên trong, vì \
                 Postman không có chỗ đặt chung"
                    .into()
            }
            Self::OwnProxy => "proxy riêng không đi theo, sang app kia phải đặt lại".into(),
            Self::HeaderPresets { names } => format!("mẫu header không đi theo: {names}"),
            Self::Tags { names } => format!("nhãn không đi theo: {names}"),
            Self::UnknownKeys { names } => format!("khóa tự ghi trong file không đi theo: {names}"),
            Self::OwnSyntax { names } => {
                format!("chỉ {APP_NAME} hiểu {names}, app khác gửi đi nguyên chữ")
            }
            Self::VaultInText { names } => format!(
                "Postman không đọc được két của {APP_NAME}: {names} thành biến bí mật để trống, tên bắt đầu \
                 bằng “vault-”, hãy điền giá trị"
            ),
            Self::VaultPointers { names } => {
                format!("biến trỏ vào két của {APP_NAME} được để trống, hãy điền giá trị: {names}")
            }
            Self::PostmanAuth { kind, reason } => match kind.as_str() {
                "loginRequest" => format!("{reason}. File ghi là không xác thực"),
                _ => reason.clone(),
            },
            Self::Link => "liên kết với request gốc không đi theo, file chứa bản đầy đủ".into(),
            Self::LinkOutside => {
                "liên kết không đi theo vì request gốc không nằm trong file; file chứa bản đầy đủ"
                    .into()
            }
            Self::SavedBodies { count } => {
                format!("chỉ body đang chọn được xuất, {count} body đã lưu khác không đi theo")
            }
            Self::Baseline => {
                "Postman không có mốc so sánh, ví dụ làm mốc thành ví dụ thường".into()
            }
            Self::OldUrlRules => {
                "file Postman không ghi được cách mã hóa URL cũ, sang Postman request được gửi theo \
                 cách mới"
                    .into()
            }
            Self::Attachment { path } => format!(
                "file đính kèm chỉ ghi đường dẫn “{path}”, nội dung không nằm trong file xuất"
            ),
            Self::AuthNotWritten { kind } => format!(
                "kiểu xác thực “{kind}” không viết được vào file .http, request được ghi không kèm nó"
            ),
            Self::AwsNeedsVsCode => "chỉ REST Client của VS Code ký được xác thực AWS".into(),
            Self::RestClientSkipsEnvFiles => {
                "REST Client của VS Code không đọc http-client.env.json: \
                 muốn gửi bằng nó, chép biến ở đây vào cài đặt rest-client.environmentVariables"
                    .into()
            }
            Self::RequestScripts => {
                "script không chạy được trong file .http, chỉ được ghi thành chú thích".into()
            }
            Self::SharedScripts => "script chung ở đây không đi theo vào file .http".into(),
            Self::RequestChecks => {
                "bảng kiểm tra không chạy được trong file .http, chỉ được ghi thành chú thích"
                    .into()
            }
            Self::SharedChecks => "bảng kiểm tra chung ở đây không đi theo vào file .http".into(),
            Self::ReaderMayNotKnow { names } => {
                format!("trình đọc file .http có thể không hiểu {names}")
            }
            Self::ExamplesNotWritten => "ví dụ đã lưu không đi theo vào file .http".into(),
            Self::BodyMarks => {
                "body có dòng mở đầu bằng ###, “< ” hoặc “> ”, trình đọc file .http sẽ hiểu khác"
                    .into()
            }
            Self::BinaryPart { name } => format!(
                "file “{name}” nằm sẵn trong request không viết được vào file .http, hãy đặt file đó cạnh file .http"
            ),
            Self::LoginOutside => {
                "request đăng nhập mà xác thực ở đây dùng không nằm trong file, nhập vào \
                 workspace khác thì phải chọn lại"
                    .into()
            }
            Self::EnvironmentsOutside => {
                "môi trường mà collection này nhắc tới không nằm trong file, nhập vào \
                 workspace khác thì phải chọn lại"
                    .into()
            }
            Self::ProtoFiles { names } => {
                format!("file định nghĩa gRPC không nằm trong file xuất, chép riêng: {names}")
            }
        }
    }
}
