//! Everything a mock needs to answer, read up front from the workspace.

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

/// The error that keeps a mock from running, written for the user.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum MockError {
    #[error("this mock is not in the workspace; it may have just been deleted")]
    NotFound,
    #[error("could not read the mock file: {0}")]
    Broken(String),
    #[error("the mock has no collection selected. Open the mock's Settings and choose one")]
    NoCollection,
    #[error("the mock's collection no longer exists. Open the mock's Settings and choose another")]
    CollectionGone,
}

/// Variables usable in a mock. Secret values are dropped right here, so they cannot slip into an answer.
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
                // A higher priority scope already declared this name, so it wins, even when it is a secret.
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

    /// Substitutes variables in the text, leaving unknown names.
    pub fn fill(&self, text: &str) -> String {
        let lookup = |name: &str| self.get(name).map(str::to_owned);
        substitute(text, &lookup, &mut vec![])
    }
}

/// A snapshot of a mock as read. When files change it is read again and replaces the running one.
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
    /// Set when the mock answers with code.
    pub(crate) code: Option<Arc<CodePlan>>,
    /// The addresses the code declares with `// @endpoint`. Absent when the mock answers with examples.
    pub declared: Option<Vec<CodeEndpoint>>,
}

impl Plan {
    /// `scopes` are the variables of the mock's chosen environment, of the collection and the globals.
    pub fn read(files: &Workspace, id: &str, scopes: &Scopes) -> Result<Self, MockError> {
        let doc = Self::doc(files, id)?;
        let is_code = doc.answers == MockAnswers::Code;
        let variables = Variables::new(scopes);
        // Code can answer by itself, so no collection is needed; when there is one it serves `pm.mock` and names calls.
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

    /// The settings written in the mock file.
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

    /// The collection request whose path best matches the call, including requests with no example.
    pub fn request_for(&self, method: &str, path: &str) -> Option<&str> {
        self.book.request_for(method, path)
    }

    pub fn endpoints(&self) -> Vec<EndpointView> {
        self.book.views()
    }

    /// What the user should know: unreadable requests, examples using secret variables.
    pub fn warnings(&self) -> &[String] {
        &self.book.warnings
    }
}
