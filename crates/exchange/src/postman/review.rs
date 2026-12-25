//! Tìm những chỗ của collection mà s1post hiểu khác hoặc chưa làm được.

use s1post_model::{BodyMode, Collection, Event, Listen, Node};
use serde_json::Value;

use crate::{Bundle, looks_secret};

/// Dấu nối các cấp trong `Note::place`.
const INSIDE: &str = " / ";

pub(super) fn review(collection: &Collection, bundle: &mut Bundle) {
    let mut found = Found::default();
    found.scripts(&collection.name, &collection.events);
    found.auth(
        &collection.name,
        collection
            .auth
            .as_ref()
            .map(|auth| (auth.kind.as_str(), &auth.params)),
    );
    for node in &collection.nodes {
        found.node(node, "");
    }
    for (place, text) in found.notes {
        bundle.note(place, text);
    }
    if let Some((first, count)) = summary(&found.credentials) {
        bundle.note(
            first,
            format!(
                "{count} chỗ ghi thẳng mật khẩu hoặc token trong phần xác thực, nên nó sẽ nằm trong \
                 file của workspace. Hãy đổi thành biến bí mật nếu workspace được đưa lên Git"
            ),
        );
    }
    let plain: Vec<&str> = collection
        .variables
        .iter()
        .filter(|variable| variable.kind.as_deref() != Some("secret"))
        .filter(|variable| match &variable.value {
            Value::String(text) => is_literal(text) && looks_secret(&variable.key, text),
            _ => false,
        })
        .map(|variable| variable.key.as_str())
        .collect();
    if !plain.is_empty() {
        bundle.note(
            collection.name.clone(),
            format!(
                "biến {} có vẻ là bí mật nhưng Postman để như biến thường, nên giá trị sẽ nằm trong \
                 file của workspace. Bấm ổ khóa ở bảng biến để giữ kín",
                plain.join(", ")
            ),
        );
    }
}

/// Tham số xác thực chứa mật khẩu hay khóa. Tên khác, như `addTokenTo`, chỉ nói cách gửi.
const SECRET_PARAMS: [&str; 10] = [
    "password",
    "token",
    "accessToken",
    "clientSecret",
    "consumerSecret",
    "tokenSecret",
    "secretKey",
    "secret",
    "privateKey",
    "authKey",
];

#[derive(Default)]
struct Found {
    notes: Vec<(String, String)>,
    /// Những chỗ có mật khẩu viết thẳng.
    credentials: Vec<String>,
}

impl Found {
    fn node(&mut self, node: &Node, parent: &str) {
        let inside = |name: &str| {
            if parent.is_empty() {
                name.to_owned()
            } else {
                format!("{parent}{INSIDE}{name}")
            }
        };
        match node {
            Node::Folder(folder) => {
                let place = inside(&folder.name);
                self.scripts(&place, &folder.events);
                self.auth(
                    &place,
                    folder
                        .auth
                        .as_ref()
                        .map(|auth| (auth.kind.as_str(), &auth.params)),
                );
                if folder
                    .extra
                    .get("variable")
                    .and_then(Value::as_array)
                    .is_some_and(|list| !list.is_empty())
                {
                    self.note(
                        &place,
                        "biến đặt ở folder chưa dùng được. Hãy chuyển chúng lên collection",
                    );
                }
                for node in &folder.nodes {
                    self.node(node, &place);
                }
            }
            Node::Item(item) => {
                let place = inside(&item.name);
                self.scripts(&place, &item.events);
                let auth = item.request.auth.as_ref();
                self.auth(&place, auth.map(|auth| (auth.kind.as_str(), &auth.params)));
                if let Some(BodyMode::Other(mode)) = item
                    .request
                    .body
                    .as_ref()
                    .and_then(|body| body.mode.as_ref())
                {
                    self.note(
                        &place,
                        format!("chưa có kiểu body “{mode}”, nên request này không có body"),
                    );
                }
            }
        }
    }

    fn note(&mut self, place: &str, text: impl Into<String>) {
        self.notes.push((place.to_owned(), text.into()));
    }

    fn scripts(&mut self, place: &str, events: &[Event]) {
        for event in events
            .iter()
            .filter(|event| !event.source.trim().is_empty())
        {
            match &event.listen {
                Listen::Other(name) => {
                    self.note(
                        place,
                        format!("script chạy ở lúc “{name}” chưa có trong s1post nên bị bỏ"),
                    );
                }
                _ if event.disabled => {
                    self.note(
                        place,
                        "script đang tắt trong Postman nên không được mang sang",
                    );
                }
                _ => {}
            }
        }
    }

    fn auth(&mut self, place: &str, auth: Option<(&str, &serde_json::Map<String, Value>)>) {
        let Some((kind, params)) = auth else { return };
        let written = params.iter().any(|(name, value)| {
            // Với API key, `key` là tên header còn `value` mới là khóa.
            let holds_secret =
                SECRET_PARAMS.contains(&name.as_str()) || (kind == "apikey" && name == "value");
            holds_secret && value.as_str().is_some_and(is_literal)
        });
        if written {
            self.credentials.push(place.to_owned());
        }
    }
}

/// Chữ thật, không phải ô trống hay `{{biến}}`.
fn is_literal(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains("{{")
}

fn summary(places: &[String]) -> Option<(String, usize)> {
    Some((places.first()?.clone(), places.len()))
}
