//! Ready-made collections for a fake API right away, without any document.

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
    /// Fields besides `id` when generated randomly.
    random: &'static str,
    /// The same fields, taken from the sent body.
    sent: &'static str,
}

impl MockTemplate {
    fn shape(self) -> Shape {
        match self {
            Self::Users => Shape {
                name: "Users",
                one: "user",
                path: "users",
                random: r#""name": "{{$randomFullName}}", "email": "{{$randomEmail}}""#,
                sent: r#""name": "{{$body 'name' 'Unnamed'}}", "email": "{{$body 'email' ''}}""#,
            },
            Self::Products => Shape {
                name: "Products",
                one: "product",
                path: "products",
                random: r#""name": "{{$randomProductName}}", "price": {{$randomPrice}}"#,
                sent: r#""name": "{{$body 'name' 'Unnamed'}}", "price": "{{$body 'price' '0'}}""#,
            },
            Self::Orders => Shape {
                name: "Orders",
                one: "order",
                path: "orders",
                random: r#""total": {{$randomPrice}}, "status": "{{$randomArrayElement}}", "createdAt": "{{$isoTimestamp}}""#,
                sent: r#""total": "{{$body 'total' '0'}}", "status": "{{$body 'status' 'new'}}""#,
            },
            Self::Posts => Shape {
                name: "Posts",
                one: "post",
                path: "posts",
                random: r#""title": "{{$randomPhrase}}", "body": "{{$randomLoremParagraph}}""#,
                sent: r#""title": "{{$body 'title' 'Untitled'}}", "body": "{{$body 'body' ''}}""#,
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
        // The random array function only has English text, so the order status is written out.
        let random = random.replace("{{$randomArrayElement}}", "new");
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
                format!("List {one}s"),
                "GET",
                &all,
                200,
                format!("[\n  {list}\n]"),
            ),
            address(
                format!("Get one {one}"),
                "GET",
                &single,
                200,
                item("\"{{id}}\""),
            ),
            address(
                format!("Create {one}"),
                "POST",
                &all,
                201,
                echo("{{$guid}}"),
            ),
            address(format!("Update {one}"), "PUT", &single, 200, echo("{{id}}")),
            address(
                format!("Delete {one}"),
                "DELETE",
                &single,
                204,
                String::new(),
            ),
        ]
    }
}
