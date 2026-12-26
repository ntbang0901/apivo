//! Collection dựng sẵn để có API giả ngay, chưa cần tài liệu nào.

use serde::Deserialize;
use ts_rs::TS;

#[derive(Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MockTemplate {
    Users,
    Products,
    Orders,
    Posts,
}

pub(super) struct Address {
    pub name: String,
    pub method: &'static str,
    pub path: String,
    pub status: u16,
    pub body: String,
}

struct Shape {
    name: &'static str,
    one: &'static str,
    path: &'static str,
    /// Các trường ngoài `id`, khi sinh ngẫu nhiên.
    random: &'static str,
    /// Cùng các trường đó, lấy từ body gửi lên.
    sent: &'static str,
}

impl MockTemplate {
    fn shape(self) -> Shape {
        match self {
            Self::Users => Shape {
                name: "Người dùng",
                one: "người dùng",
                path: "users",
                random: r#""name": "{{$randomFullName}}", "email": "{{$randomEmail}}""#,
                sent: r#""name": "{{$body 'name' 'Chưa đặt tên'}}", "email": "{{$body 'email' ''}}""#,
            },
            Self::Products => Shape {
                name: "Sản phẩm",
                one: "sản phẩm",
                path: "products",
                random: r#""name": "{{$randomProductName}}", "price": {{$randomPrice}}"#,
                sent: r#""name": "{{$body 'name' 'Chưa đặt tên'}}", "price": "{{$body 'price' '0'}}""#,
            },
            Self::Orders => Shape {
                name: "Đơn hàng",
                one: "đơn hàng",
                path: "orders",
                random: r#""total": {{$randomPrice}}, "status": "{{$randomArrayElement}}", "createdAt": "{{$isoTimestamp}}""#,
                sent: r#""total": "{{$body 'total' '0'}}", "status": "{{$body 'status' 'mới'}}""#,
            },
            Self::Posts => Shape {
                name: "Bài viết",
                one: "bài viết",
                path: "posts",
                random: r#""title": "{{$randomPhrase}}", "body": "{{$randomLoremParagraph}}""#,
                sent: r#""title": "{{$body 'title' 'Chưa đặt tên'}}", "body": "{{$body 'body' ''}}""#,
            },
        }
    }

    pub(super) fn name(self) -> &'static str {
        self.shape().name
    }

    pub(super) fn addresses(self) -> Vec<Address> {
        let Shape {
            one,
            path,
            random,
            sent,
            ..
        } = self.shape();
        // Hàm chọn ngẫu nhiên trong mảng chỉ có chữ tiếng Anh, nên trạng thái đơn viết thẳng.
        let random = random.replace("{{$randomArrayElement}}", "mới");
        let item = |id: &str| format!("{{\"id\": {id}, {random}}}");
        let echo = |id: &str| format!("{{\"id\": \"{id}\", {sent}}}");
        let list = [item("1"), item("2"), item("3")].join(",\n  ");
        let all = format!("/{path}");
        let single = format!("/{path}/:id");
        let address = |name: String, method, path: &str, status, body| Address {
            name,
            method,
            path: path.to_owned(),
            status,
            body,
        };
        vec![
            address(
                format!("Danh sách {one}"),
                "GET",
                &all,
                200,
                format!("[\n  {list}\n]"),
            ),
            address(
                format!("Xem một {one}"),
                "GET",
                &single,
                200,
                item("\"{{id}}\""),
            ),
            address(format!("Tạo {one}"), "POST", &all, 201, echo("{{$guid}}")),
            address(format!("Sửa {one}"), "PUT", &single, 200, echo("{{id}}")),
            address(format!("Xóa {one}"), "DELETE", &single, 204, String::new()),
        ]
    }
}
