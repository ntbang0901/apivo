use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::RequestDoc;

/// Cho biết request này lấy nội dung từ một request khác.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct LinkDoc {
    /// ID của bản gốc.
    pub to: String,
    /// Những phần viết riêng. Phần không có ở đây thì đọc từ bản gốc, và không nằm trong file này.
    pub own: Vec<LinkPart>,
}

/// Khai một lần các trường của từng phần, để lúc chép, lúc so sánh và lúc ghi file không lệch nhau.
macro_rules! parts {
    ($($part:ident: $($field:ident = $key:literal),+;)+) => {
        /// Một phần của request theo bản gốc hoặc viết riêng được. Mỗi phần ứng với một mục người dùng
        /// thấy trong khung soạn.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase")]
        pub enum LinkPart {
            $($part,)+
        }

        impl LinkPart {
            pub const ALL: &'static [Self] = &[$(Self::$part,)+];

            /// Các khóa của phần này trong file.
            pub(crate) fn keys(self) -> &'static [&'static str] {
                match self {
                    $(Self::$part => &[$($key,)+],)+
                }
            }

            pub(crate) fn is_same(self, a: &RequestDoc, b: &RequestDoc) -> bool {
                match self {
                    $(Self::$part => $(a.$field == b.$field)&&+,)+
                }
            }

            pub(crate) fn copy(self, from: &RequestDoc, to: &mut RequestDoc) {
                match self {
                    $(Self::$part => {
                        $(to.$field = from.$field.clone();)+
                    })+
                }
            }
        }
    };
}

parts! {
    Name: name = "name";
    Address: method = "method", url = "url";
    Params: params = "params", path_params = "pathParams";
    Auth: auth = "auth";
    Headers: headers = "headers";
    Body: body = "body", saved_bodies = "savedBodies";
    Scripts: scripts = "scripts", checks = "checks";
    Settings: settings = "settings";
    Docs: description = "description", tags = "tags";
    Examples: examples = "examples";
}

impl RequestDoc {
    /// Nội dung đủ mọi phần: phần riêng lấy ở đây, phần còn lại lấy của bản gốc.
    pub(crate) fn over(&self, origin: &Self) -> Self {
        let mut full = origin.clone();
        full.link = self.link.clone();
        for part in self.own_parts() {
            part.copy(self, &mut full);
        }
        full.extra.extend(self.extra.clone());
        full
    }

    /// Khóa lạ giống hệt bản gốc thì không cần ghi lại ở bản liên kết.
    pub(crate) fn drop_shared_extra(&mut self, origins: &[&Self]) {
        self.extra.retain(|key, value| {
            let mut origins = origins.iter();
            origins.all(|origin| origin.extra.get(key) != Some(value))
        });
    }

    /// Phần nào không giống bản nào trong `origins` thì từ giờ là viết riêng, để không mất chữ người
    /// dùng đã gõ.
    pub(crate) fn claim_differences(&mut self, origins: &[&Self]) {
        let Some(mut link) = self.link.take() else {
            return;
        };
        link.own = LinkPart::ALL
            .iter()
            .copied()
            .filter(|part| {
                let mut origins = origins.iter();
                link.own.contains(part) || !origins.any(|origin| part.is_same(self, origin))
            })
            .collect();
        self.link = Some(link);
    }

    /// Trường này viết trong chính request, chứ không lấy từ bản gốc. `key` là tên trong file.
    pub fn owns(&self, key: &str) -> bool {
        let mut parts = LinkPart::ALL.iter();
        let part = parts.find(|part| part.keys().contains(&key));
        part.is_none_or(|part| self.writes(*part))
    }

    pub(crate) fn writes(&self, part: LinkPart) -> bool {
        let link = self.link.as_ref();
        link.is_none_or(|link| link.own.contains(&part))
    }

    fn own_parts(&self) -> Vec<LinkPart> {
        self.link
            .as_ref()
            .map(|link| link.own.clone())
            .unwrap_or_default()
    }
}
