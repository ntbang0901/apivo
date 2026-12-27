//! Mọi thứ một mock cần để trả lời, đọc sẵn từ workspace.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use s1post_core::{Scopes, value_in_request};
use s1post_model::substitute;
use s1post_store::{Doc, MockAnswers, MockDoc, MockMatch, MockScenario, Workspace};

use crate::{
    code::{CodeEndpoint, CodePlan, endpoints as code_endpoints},
    examples::{Book, EndpointView},
};

/// Lỗi giữ cho mock không chạy được, viết cho người dùng.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum MockError {
    #[error("không có mock này trong workspace, có thể nó vừa bị xóa")]
    NotFound,
    #[error("file của mock không đọc được: {0}")]
    Broken(String),
    #[error("mock chưa chọn collection. Mở phần Cài đặt của mock để chọn")]
    NoCollection,
    #[error("collection của mock không còn. Mở phần Cài đặt của mock để chọn collection khác")]
    CollectionGone,
}

/// Biến dùng được trong mock. Giá trị bí mật bị bỏ ngay ở đây nên không thể lọt vào câu trả lời.
#[derive(Clone, Debug, Default)]
pub(crate) struct Variables {
    values: HashMap<String, String>,
    secrets: HashSet<String>,
}

impl Variables {
    pub fn new(scopes: &Scopes) -> Self {
        let mut all = Self::default();
        let layers = [
            &scopes.local,
            &scopes.data,
            &scopes.environment,
            &scopes.collection,
            &scopes.globals,
        ];
        for layer in layers {
            for variable in &layer.values {
                let name = &variable.key;
                // Phạm vi ưu tiên hơn đã khai tên này thì nó thắng, kể cả khi nó là bí mật.
                if all.values.contains_key(name) || all.secrets.contains(name) {
                    continue;
                }
                let Some(active) = layer.find(name) else {
                    continue;
                };
                let text = value_in_request(&active.value);
                if active.kind.as_deref() == Some("secret") || text.contains("{{vault:") {
                    all.secrets.insert(name.clone());
                } else {
                    all.values.insert(name.clone(), text);
                }
            }
        }
        all
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    pub fn is_secret(&self, name: &str) -> bool {
        self.secrets.contains(name)
    }

    /// Thay biến trong chữ, để nguyên tên chưa biết.
    pub fn fill(&self, text: &str) -> String {
        let lookup = |name: &str| self.get(name).map(str::to_owned);
        substitute(text, &lookup, &mut vec![])
    }
}

/// Ảnh chụp của một mock lúc đọc. File đổi thì đọc lại và thay cho bản đang chạy.
pub struct Plan {
    pub id: String,
    pub name: String,
    pub collection: String,
    pub port: u16,
    pub(crate) cors: bool,
    pub(crate) matching: MockMatch,
    pub(crate) scenarios: Vec<MockScenario>,
    default_scenario: String,
    pub(crate) book: Book,
    pub(crate) variables: Variables,
    /// Có khi mock trả lời bằng code.
    pub(crate) code: Option<Arc<CodePlan>>,
    /// Địa chỉ mà code khai báo bằng `// @endpoint`. Vắng mặt khi mock trả lời bằng ví dụ.
    pub declared: Option<Vec<CodeEndpoint>>,
}

impl Plan {
    /// `scopes` là biến của môi trường mock đã chọn, của collection và biến toàn cục.
    pub fn read(files: &Workspace, id: &str, scopes: &Scopes) -> Result<Self, MockError> {
        let doc = Self::doc(files, id)?;
        let is_code = doc.answers == MockAnswers::Code;
        let variables = Variables::new(scopes);
        // Code tự trả lời được nên không cần collection; có thì dùng để `pm.mock` và đặt tên lời gọi.
        let (collection, book) = match &doc.collection {
            Some(collection) => {
                let found = files.get(collection);
                if found.is_ok_and(|found| matches!(found.doc.as_ref(), Doc::Collection(_))) {
                    let book = Book::read(files, collection, &variables);
                    (collection.clone(), book)
                } else if is_code {
                    (String::new(), Book::default())
                } else {
                    return Err(MockError::CollectionGone);
                }
            }
            None if is_code => (String::new(), Book::default()),
            None => return Err(MockError::NoCollection),
        };
        let code = is_code
            .then(|| CodePlan::read(files, id, doc, scopes, &variables))
            .flatten()
            .map(Arc::new);
        let default_scenario = doc
            .default_scenario()
            .map_or_else(String::new, |one| one.name.clone());
        Ok(Self {
            id: id.to_owned(),
            name: doc.name.clone(),
            collection,
            port: doc.port,
            cors: doc.cors,
            matching: doc.matching.clone(),
            scenarios: doc.scenarios.clone(),
            default_scenario,
            book,
            variables,
            code,
            declared: is_code.then(|| code_endpoints(doc)),
        })
    }

    /// Cài đặt ghi trong file của mock.
    pub fn doc<'a>(files: &'a Workspace, id: &str) -> Result<&'a MockDoc, MockError> {
        let entry = files.get(id).map_err(|_| MockError::NotFound)?;
        if let Some(problem) = &entry.problem {
            return Err(MockError::Broken(problem.message.clone()));
        }
        match entry.doc.as_ref() {
            Doc::Mock(doc) => Ok(doc),
            _ => Err(MockError::NotFound),
        }
    }

    pub fn default_scenario(&self) -> &str {
        &self.default_scenario
    }

    pub(crate) fn scenario(&self, name: &str) -> Option<&MockScenario> {
        self.scenarios.iter().find(|one| one.name == name)
    }

    pub fn has_scenario(&self, name: &str) -> bool {
        self.scenario(name).is_some()
    }

    /// Request của collection có đường dẫn khớp lời gọi nhất, kể cả request chưa có ví dụ.
    pub fn request_for(&self, method: &str, path: &str) -> Option<&str> {
        self.book.request_for(method, path)
    }

    pub fn endpoints(&self) -> Vec<EndpointView> {
        self.book.views()
    }

    /// Những điều người dùng nên biết: request không đọc được, ví dụ dùng biến bí mật.
    pub fn warnings(&self) -> &[String] {
        &self.book.warnings
    }
}
