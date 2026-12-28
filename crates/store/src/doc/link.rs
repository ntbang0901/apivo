use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::RequestDoc;

/// Says that this request takes its content from another request.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct LinkDoc {
    /// ID of the original.
    pub to: String,
    /// The parts written here. A part not listed is read from the original and is not in this file.
    pub own: Vec<LinkPart>,
}

/// Declares the fields of each part once, so copying, comparing and writing files cannot drift
/// apart.
macro_rules! parts {
    ($($part:ident: $($field:ident = $key:literal),+;)+) => {
        /// A part of a request that can follow the original or be written separately. Each part
        /// matches one section the user sees in the editor.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase")]
        pub enum LinkPart {
            $($part,)+
        }

        impl LinkPart {
            pub const ALL: &'static [Self] = &[$(Self::$part,)+];

            /// The keys of this part in the file.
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
    /// The full content: own parts taken from here, the rest from the original.
    pub(crate) fn over(&self, origin: &Self) -> Self {
        let mut full = origin.clone();
        full.link = self.link.clone();
        for part in self.own_parts() {
            part.copy(self, &mut full);
        }
        full.extra.extend(self.extra.clone());
        full
    }

    /// An unknown key identical to the original's need not be written again in the linked copy.
    pub(crate) fn drop_shared_extra(&mut self, origins: &[&Self]) {
        self.extra.retain(|key, value| {
            let mut origins = origins.iter();
            origins.all(|origin| origin.extra.get(key) != Some(value))
        });
    }

    /// A part that matches none of the `origins` is written separately from now on, so typed text
    /// is not lost.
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

    /// This field is written in the request itself, not taken from the original. `key` is the name
    /// in the file.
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
