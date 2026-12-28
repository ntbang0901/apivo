//! Nested resources become folders, methods become requests.

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use s1post_exchange::{
    Addresses, Beside, Bundle, Endpoint, Unreadable, Variables, add_review_notes,
    avoid_environments, xml::Element,
};
use s1post_store::{AuthDoc, CollectionDoc, Doc, Field, FolderDoc, Tree, VariableDoc, id_from};

use super::request::{Call, request};
use crate::xsd::{Schemas, Sources};

/// Resource types, methods and representations declared once at the top and referenced by `href="#id"`.
pub struct Declarations<'a> {
    pub named: HashMap<&'a str, &'a Element>,
}

impl<'a> Declarations<'a> {
    fn of(sources: &'a Sources) -> Self {
        let mut named = HashMap::new();
        for file in &sources.files {
            for element in file.document.root.descendants() {
                if let Some(id) = element.attribute("id") {
                    named.entry(id).or_insert(element);
                }
            }
        }
        Self { named }
    }

    /// The element referenced by `href`, or the element itself.
    pub fn follow(&self, element: &'a Element) -> &'a Element {
        match element.value("href").rsplit_once('#') {
            Some((_, id)) => self.named.get(id).copied().unwrap_or(element),
            None => element,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub optional: bool,
    pub examples: bool,
}

pub struct Builder<'s, 'a> {
    pub declared: Declarations<'a>,
    pub schemas: &'s Schemas<'a>,
    pub prefixes: &'s [(String, String)],
    pub settings: Settings,
    /// Variables for blanks in the middle of a path segment.
    pub variables: RefCell<Vec<VariableDoc>>,
}

/// A path segment joined from parent to child, and the parameters shared by the methods below.
#[derive(Clone, Default)]
pub struct Path<'a> {
    pub url: String,
    pub path: String,
    pub params: Vec<&'a Element>,
    pub endpoint_params: Vec<Field>,
    pub login: Option<AuthDoc>,
}

pub fn build(
    sources: &Sources,
    settings: Settings,
    beside: &dyn Beside,
    file_name: &str,
) -> Result<Bundle, Unreadable> {
    let root = &sources.files[0].document.root;
    let schemas = sources.schemas();
    let prefixes = sources.prefixes();
    let builder = Builder {
        declared: Declarations::of(sources),
        schemas: &schemas,
        prefixes: &prefixes,
        settings,
        variables: RefCell::default(),
    };
    let title = root
        .children_named("doc")
        .filter_map(|doc| doc.attribute("title"))
        .next()
        .map(str::to_owned);
    let name = title.unwrap_or_else(|| {
        let stem = file_name.split(['.', '?']).find(|part| !part.is_empty());
        stem.unwrap_or("WADL").to_owned()
    });
    let id = id_from(&format!("wadl {name}"));
    let mut bundle = Bundle::default();
    let mut addresses = Addresses::default();
    let mut hidden = Variables::default();
    let mut children = vec![];
    for (index, resources) in root.children_named("resources").enumerate() {
        let Endpoint {
            url, params, login, ..
        } = addresses.without_secrets(resources.value("base"), beside.address(), &mut hidden);
        let base = Path {
            url,
            endpoint_params: params,
            login,
            ..Path::default()
        };
        let owner = match index {
            0 => id.clone(),
            _ => id_from(&format!("{id} {index}")),
        };
        children.extend(builder.resources(resources, &base, &owner, 0));
    }
    if children.is_empty() {
        return Err(Unreadable::new("This WADL declares no methods"));
    }
    let mut variables = addresses.variables;
    variables.extend(hidden.list.iter().cloned());
    for one in builder.variables.into_inner() {
        if variables.iter().all(|known| known.name != one.name) {
            variables.push(one);
        }
    }
    bundle.collections.push(Tree {
        id,
        doc: Arc::new(Doc::Collection(CollectionDoc {
            name,
            description: documentation(root),
            variables,
            ..CollectionDoc::default()
        })),
        children,
    });
    avoid_environments(&mut bundle, &mut hidden, beside);
    if !hidden.secrets.is_empty() {
        add_review_notes(&mut bundle, &hidden);
    }
    Ok(bundle)
}

/// Nested resources rarely exceed a few levels; deeper means `resource_type`s referring to each other.
const DEEPEST: usize = 32;

impl<'a> Builder<'_, 'a> {
    /// Two sibling resources may share a path, but each needs its own ID.
    fn resources(
        &self,
        parent: &'a Element,
        path: &Path<'a>,
        owner: &str,
        depth: usize,
    ) -> Vec<Tree> {
        let mut taken: HashMap<&str, usize> = HashMap::new();
        let mut found = vec![];
        for resource in parent.children_named("resource") {
            let count = taken.entry(resource.value("path")).or_default();
            *count += 1;
            let owner = match *count {
                1 => owner.to_owned(),
                count => id_from(&format!("{owner} {count}")),
            };
            found.extend(self.resource(resource, path, &owner, depth));
        }
        found
    }

    /// A resource with several things inside becomes a folder, one with a single method a request.
    fn resource(
        &self,
        resource: &'a Element,
        parent: &Path<'a>,
        owner: &str,
        depth: usize,
    ) -> Vec<Tree> {
        if depth > DEEPEST {
            return vec![];
        }
        let segment = resource.value("path").trim_matches('/');
        let mut here = parent.clone();
        if !segment.is_empty() {
            let segment = without_patterns(segment);
            here.url = format!("{}/{segment}", here.url);
            here.path = format!("{}/{segment}", here.path);
        }
        here.params.extend(resource.children_named("param"));
        let mut methods: Vec<&Element> = resource.children_named("method").collect();
        for kind in resource.value("type").split_whitespace() {
            let id = kind.rsplit('#').next().unwrap_or_default();
            if let Some(kind) = self.declared.named.get(id) {
                here.params.extend(kind.children_named("param"));
                methods.extend(kind.children_named("method"));
            }
        }
        let id = id_from(&format!("{owner} {segment}"));
        let is_leaf = resource.children_named("resource").next().is_none();
        let mut taken: HashMap<String, usize> = HashMap::new();
        let mut children: Vec<Tree> = methods
            .into_iter()
            .map(|method| {
                let method = self.declared.follow(method);
                let call = Call {
                    method,
                    path: &here,
                };
                let mut doc = request(self, &call, &id);
                let count = taken.entry(doc.name.clone()).or_default();
                *count += 1;
                if *count > 1 {
                    doc.name = format!("{} {count}", doc.name);
                }
                Tree {
                    id: id_from(&format!("{id} {}", doc.name)),
                    doc: Arc::new(Doc::Request(Box::new(doc))),
                    children: vec![],
                }
            })
            .collect();
        children.extend(self.resources(resource, &here, &id, depth + 1));
        if children.is_empty() || (is_leaf && children.len() == 1) {
            return children;
        }
        vec![Tree {
            id,
            doc: Arc::new(Doc::Folder(FolderDoc {
                name: if segment.is_empty() {
                    "/".to_owned()
                } else {
                    segment.to_owned()
                },
                description: documentation(resource),
                ..FolderDoc::default()
            })),
            children,
        }]
    }
}

/// `{id: [0-9]+}` becomes `{id}`.
fn without_patterns(segment: &str) -> String {
    let mut out = String::new();
    let mut rest = segment;
    while let Some(open) = rest.find('{') {
        let mut depth = 0;
        let close = rest[open..].char_indices().find(|(_, letter)| {
            match letter {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let Some((length, _)) = close else { break };
        let name = &rest[open + 1..open + length];
        let name = name.split(':').next().unwrap_or_default().trim();
        out.push_str(&rest[..open]);
        out.push('{');
        out.push_str(name);
        out.push('}');
        rest = &rest[open + length + 1..];
    }
    out + rest
}

pub fn documentation(element: &Element) -> String {
    let texts: Vec<String> = element
        .children_named("doc")
        .map(|doc| doc.text().trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect();
    texts.join("\n\n")
}
