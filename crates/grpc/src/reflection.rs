//! Hỏi server về định nghĩa của chính nó. Đây chỉ là phần hỏi gì tiếp theo; nơi gọi lo việc gửi.

use std::collections::{BTreeMap, HashSet};

use prost::Message;
use prost_types::FileDescriptorProto;

/// Nhiều hơn thế này là server đang trả lời linh tinh.
const MAX_FILES: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V1,
    /// Server cũ chỉ có bản này.
    V1Alpha,
}

impl Version {
    /// Đường dẫn của method reflection.
    pub fn path(self) -> &'static str {
        match self {
            Self::V1 => "grpc.reflection.v1.ServerReflection/ServerReflectionInfo",
            Self::V1Alpha => "grpc.reflection.v1alpha.ServerReflection/ServerReflectionInfo",
        }
    }
}

#[derive(Clone, PartialEq, prost::Message)]
struct Request {
    #[prost(oneof = "Ask", tags = "3, 4, 7")]
    ask: Option<Ask>,
}

#[derive(Clone, PartialEq, prost::Oneof)]
enum Ask {
    #[prost(string, tag = "3")]
    FileByFilename(String),
    #[prost(string, tag = "4")]
    FileContainingSymbol(String),
    #[prost(string, tag = "7")]
    ListServices(String),
}

#[derive(Clone, PartialEq, prost::Message)]
struct Response {
    #[prost(oneof = "Answer", tags = "4, 6, 7")]
    answer: Option<Answer>,
}

#[derive(Clone, PartialEq, prost::Oneof)]
enum Answer {
    #[prost(message, tag = "4")]
    Files(Files),
    #[prost(message, tag = "6")]
    Services(Services),
    #[prost(message, tag = "7")]
    Error(Refusal),
}

#[derive(Clone, PartialEq, prost::Message)]
struct Files {
    #[prost(bytes = "vec", repeated, tag = "1")]
    descriptors: Vec<Vec<u8>>,
}

#[derive(Clone, PartialEq, prost::Message)]
struct Services {
    #[prost(message, repeated, tag = "1")]
    listed: Vec<Named>,
}

#[derive(Clone, PartialEq, prost::Message)]
struct Named {
    #[prost(string, tag = "1")]
    name: String,
}

#[derive(Clone, PartialEq, prost::Message)]
struct Refusal {
    #[prost(int32, tag = "1")]
    code: i32,
    #[prost(string, tag = "2")]
    message: String,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReflectError {
    #[error("server không trả lời được câu hỏi về danh sách service: {0}")]
    Refused(String),
    #[error("server trả lời reflection không đúng dạng")]
    Broken,
    #[error("server trả về quá {MAX_FILES} file định nghĩa")]
    TooMany,
}

/// Một lượt hỏi trên một stream: nhận câu trả lời, đưa ra những câu hỏi kế tiếp.
#[derive(Debug, Default)]
pub struct Reflection {
    /// Số câu hỏi chưa có câu trả lời.
    waiting: usize,
    files: BTreeMap<String, Vec<u8>>,
    asked: HashSet<String>,
}

impl Reflection {
    /// Trả kèm câu hỏi đầu tiên.
    pub fn start() -> (Self, Vec<u8>) {
        let this = Self {
            waiting: 1,
            ..Self::default()
        };
        (this, question(Ask::ListServices(String::new())))
    }

    pub fn receive(&mut self, data: &[u8]) -> Result<Vec<Vec<u8>>, ReflectError> {
        let response = Response::decode(data).map_err(|_| ReflectError::Broken)?;
        let first = self.files.is_empty() && self.asked.is_empty();
        self.waiting = self.waiting.checked_sub(1).ok_or(ReflectError::Broken)?;
        let mut next = vec![];
        match response.answer {
            Some(Answer::Services(services)) => {
                for service in services.listed {
                    // Chính service reflection thì không ai cần gọi.
                    if !service.name.starts_with("grpc.reflection.") {
                        next.push(question(Ask::FileContainingSymbol(service.name)));
                    }
                }
            }
            Some(Answer::Files(files)) => self.keep(files.descriptors, &mut next)?,
            Some(Answer::Error(refusal)) if first => {
                return Err(ReflectError::Refused(refusal.message));
            }
            // Thiếu một file thì service dùng nó sẽ được báo là không dùng được.
            Some(Answer::Error(_)) => {}
            None => return Err(ReflectError::Broken),
        }
        self.waiting += next.len();
        Ok(next)
    }

    fn keep(&mut self, files: Vec<Vec<u8>>, next: &mut Vec<Vec<u8>>) -> Result<(), ReflectError> {
        let mut needed = vec![];
        for data in files {
            let file =
                FileDescriptorProto::decode(data.as_slice()).map_err(|_| ReflectError::Broken)?;
            self.asked.insert(file.name().to_owned());
            needed.extend(file.dependency.iter().cloned());
            self.files.insert(file.name().to_owned(), data);
        }
        if self.files.len() > MAX_FILES {
            return Err(ReflectError::TooMany);
        }
        for name in needed {
            if !self.files.contains_key(&name) && self.asked.insert(name.clone()) {
                next.push(question(Ask::FileByFilename(name)));
            }
        }
        Ok(())
    }

    pub fn is_done(&self) -> bool {
        self.waiting == 0
    }

    /// Các `FileDescriptorProto` đã nhận, cho [`crate::Schema::from_files`].
    pub fn into_files(self) -> Vec<Vec<u8>> {
        self.files.into_values().collect()
    }
}

fn question(ask: Ask) -> Vec<u8> {
    Request { ask: Some(ask) }.encode_to_vec()
}
