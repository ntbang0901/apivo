//! Asks a server for its own definitions. This is only what to ask next; sending is the caller's job.

use std::collections::{BTreeMap, HashSet};

use prost::Message;
use prost_types::FileDescriptorProto;

/// More than this means the server is answering nonsense.
const MAX_FILES: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V1,
    /// Old servers only have this version.
    V1Alpha,
}

impl Version {
    /// The path of the reflection method.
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
    #[error("the server did not answer the request for its service list: {0}")]
    Refused(String),
    #[error("the server sent an invalid reflection response")]
    Broken,
    #[error("the server returned more than {MAX_FILES} definition files")]
    TooMany,
}

/// One round of questions on a stream: takes an answer, produces the next questions.
#[derive(Debug, Default)]
pub struct Reflection {
    /// Number of questions not answered yet.
    waiting: usize,
    files: BTreeMap<String, Vec<u8>>,
    asked: HashSet<String>,
}

impl Reflection {
    /// Returns along with the first question.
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
                    // Nobody needs to call the reflection service itself.
                    if !service.name.starts_with("grpc.reflection.") {
                        next.push(question(Ask::FileContainingSymbol(service.name)));
                    }
                }
            }
            Some(Answer::Files(files)) => self.keep(files.descriptors, &mut next)?,
            Some(Answer::Error(refusal)) if first => {
                return Err(ReflectError::Refused(refusal.message));
            }
            // With a file missing, services using it are reported as unusable.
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

    /// The `FileDescriptorProto`s received, for [`crate::Schema::from_files`].
    pub fn into_files(self) -> Vec<Vec<u8>> {
        self.files.into_values().collect()
    }
}

fn question(ask: Ask) -> Vec<u8> {
    Request { ask: Some(ask) }.encode_to_vec()
}
