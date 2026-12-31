//! Build a collection from the common model of an API.

mod address;
mod auth;
mod body;
mod examples;
mod folders;
mod form;
mod notes;
mod param;
mod request;
mod scheme;
mod server;
#[cfg(test)]
pub(crate) mod tests;
mod text;
mod variables;
mod xml;

use std::sync::Arc;

use apivo_exchange::Bundle;
use apivo_store::{CollectionDoc, Doc, RequestDoc, Tree, id_from};

use self::{auth::Shared, notes::Notes, variables::Variables};
use crate::{
    model::{Api, Operation},
    schema::{Sampler, Schemas, Side},
};

/// What the user chose when importing.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub names: Names,
    pub folders: Folders,
    /// Also enable the parameters that are not required.
    pub optional: bool,
    /// Write type names, such as `<string>`, instead of sample data.
    pub types: bool,
    pub deprecated: bool,
    pub examples: bool,
    /// Record on each request the operation it was made from.
    pub marks: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Names {
    Summary,
    Id,
    Address,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folders {
    Tags,
    Paths,
    None,
}

struct Builder<'s, 'a> {
    schemas: &'s Schemas<'a>,
    api: &'s Api<'a>,
    settings: Settings,
    /// ID of the collection. Every ID inside derives from it, so importing again recognises the old items.
    id: String,
    variables: Variables,
    shared: Shared<'a>,
    notes: Notes,
}

/// Kind of call, since webhooks and callbacks do not go to the API's server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Api,
    Webhook,
    Callback,
}

pub fn build<'a>(schemas: &Schemas<'a>, api: &Api<'a>, settings: Settings) -> Bundle {
    let first = api.operations.first().map_or("", |one| one.path);
    let own = [api.title, first].into_iter().find(|text| !text.is_empty());
    let mut builder = Builder {
        schemas,
        api,
        settings,
        id: id_from(&format!("api {}", own.unwrap_or_default())),
        variables: Variables::default(),
        shared: Shared::default(),
        notes: Notes::default(),
    };
    builder.run()
}

impl<'s, 'a> Builder<'s, 'a> {
    fn run(&mut self) -> Bundle {
        let api = self.api;
        for issue in &api.issues {
            self.issue("", issue);
        }
        let environments = self.servers();
        self.share_auth();

        let mut placed = vec![];
        for operation in self.wanted(&api.operations) {
            let id = self.id_of(operation, "");
            let request = self.request(operation, &id, Target::Api);
            let request = self.stamped(request, operation, "");
            placed.push((operation, leaf(id, request)));
        }
        let mut children = self.in_folders(placed);
        children.extend(self.webhooks());
        children.extend(self.callbacks());

        let collection = Tree {
            id: self.id.clone(),
            doc: Arc::new(Doc::Collection(CollectionDoc {
                name: api.title.to_owned(),
                description: text::about(api),
                auth: self.shared.auth.clone(),
                variables: self.variables.take(),
                environments: environments
                    .iter()
                    .filter_map(|one| Some(one.extra.get("id")?.as_str()?.to_owned()))
                    .collect(),
                ..CollectionDoc::default()
            })),
            children,
        };
        let (notes, unlisted) = self.notes.finish(&collection);
        Bundle {
            notes,
            unlisted,
            collections: vec![collection],
            environments,
            ..Bundle::default()
        }
    }

    fn wanted(&self, operations: &'s [Operation<'a>]) -> Vec<&'s Operation<'a>> {
        let is_wanted = |one: &&Operation| self.settings.deprecated || !one.is_deprecated;
        operations.iter().filter(is_wanted).collect()
    }

    fn id_of(&self, operation: &Operation, group: &str) -> String {
        let Operation { method, path, .. } = operation;
        id_from(&format!("{} {group} {method} {path}", self.id))
    }

    /// `group` tells apart the calls that are not requests to the API, which may share an address.
    fn stamped(&self, mut request: RequestDoc, operation: &Operation, group: &str) -> RequestDoc {
        if self.settings.marks {
            let Operation {
                method, path, id, ..
            } = operation;
            let at = format!("{group} {method} {path}");
            crate::drift::stamp(&mut request, at.trim_start().to_owned(), id);
        }
        request
    }

    fn sampler(&self, side: Side) -> Sampler<'_, 'a> {
        Sampler::new(self.schemas, side, self.settings.types)
    }

    fn webhooks(&mut self) -> Option<Tree> {
        let mut children = vec![];
        for operation in self.wanted(&self.api.webhooks) {
            let id = self.id_of(operation, "webhook");
            let request = self.request(operation, &id, Target::Webhook);
            let request = self.stamped(request, operation, "webhook");
            children.push(leaf(id, request));
        }
        if children.is_empty() {
            return None;
        }
        self.notes.add(
            "",
            "The requests in the Webhooks folder are calls the API will send to your server. \
            To try them, put the address that receives them in the webhookUrl variable",
        );
        Some(self.folder("Webhooks", "Webhooks", String::new(), children))
    }

    fn callbacks(&mut self) -> Option<Tree> {
        let mut children: Vec<Tree> = vec![];
        for operation in self.wanted(&self.api.operations) {
            for callback in self.wanted(&operation.callbacks) {
                self.callback_in(operation, callback, &mut children);
            }
        }
        if children.is_empty() {
            return None;
        }
        self.notes.add(
            "",
            "The requests in the Callbacks folder are calls the API will send back to you, at the address \
            you gave it. To try them, put that address in the variables they use",
        );
        Some(self.folder("Callbacks", "Callbacks", String::new(), children))
    }
}

impl<'a> Builder<'_, 'a> {
    /// Many operations often share one callback, which then needs a single request. Two different callbacks may also
    /// send to the same address, so the content has to be compared to know whether they are the same.
    fn callback_in(
        &mut self,
        operation: &Operation<'a>,
        callback: &Operation<'a>,
        children: &mut Vec<Tree>,
    ) {
        let Operation { method, path, .. } = operation;
        let owner = format!("callback {method} {path} {}", callback.summary);
        let numbered = (2..).map(|number| format!("{owner} {number}"));
        let groups = ["callback".to_owned(), owner.clone()];
        for group in groups.into_iter().chain(numbered) {
            let id = self.id_of(callback, &group);
            let request = self.request(callback, &id, Target::Callback);
            let request = self.stamped(request, callback, &group);
            let new = leaf(id, request);
            match children.iter().find(|known| known.id == new.id) {
                Some(known) if same_request(known, &new) => return,
                Some(_) => {}
                None => return children.push(new),
            }
        }
    }
}

/// Two operations may give the same callback; their records differ only in where each was declared.
fn same_request(one: &Tree, other: &Tree) -> bool {
    let content = |tree: &Tree| match tree.doc.as_ref() {
        Doc::Request(doc) => {
            let mut doc = doc.clone();
            doc.extra.shift_remove(apivo_store::SPEC_KEY);
            Some(doc)
        }
        _ => None,
    };
    content(one) == content(other)
}

fn leaf(id: String, doc: RequestDoc) -> Tree {
    Tree {
        id,
        doc: Arc::new(Doc::Request(Box::new(doc))),
        children: vec![],
    }
}
