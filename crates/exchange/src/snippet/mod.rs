//! Write a request as code of some language.
//!
//! Pure functions: the caller passes the fully built request, auth included. Variables left in the text stay as
//! `{{name}}`, and all text goes through `quote` so it cannot break the code.

mod c;
mod code;
mod csharp;
mod dart;
mod form;
mod gap;
mod go;
mod http;
mod java;
mod javascript;
mod kotlin;
mod node;
mod objective_c;
mod ocaml;
mod option;
mod php;
mod powershell;
mod python;
mod quote;
mod r;
mod request;
mod ruby;
mod rust;
mod shell;
mod swift;

use serde_json::{Map, Value};

use crate::{Chosen, OptionSpec};
use code::Code;
pub use gap::Gap;
pub use request::{Login, PartContent, SnippetBody, SnippetPart, SnippetRequest};

/// A language together with its library.
pub struct Target {
    pub id: &'static str,
    pub language: &'static str,
    pub library: &'static str,
    /// Name of the editor's syntax highlighter.
    pub highlight: &'static str,
    pub options: &'static [OptionSpec],
    /// Auth types the library can do itself from a name and password.
    pub logins: &'static [&'static str],
    lacks: &'static [Gap],
    /// The library adds `Content-Type` itself when sending a form.
    types_forms: bool,
    /// Two headers of the same name cannot be sent, so they must be merged.
    joins_headers: bool,
    write: fn(&SnippetRequest, &Chosen, &mut Code),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub code: String,
    pub gaps: Vec<Gap>,
}

impl Target {
    /// Whether the library can authenticate with exactly these params. An AWS signature in the URL is only
    /// possible with `apivo`.
    pub fn logs_in(&self, login: &Login) -> bool {
        let known = self.logins.contains(&login.kind.as_str());
        known && (self.id == shell::apivo::TARGET.id || login.get("addAuthDataToQuery") != "true")
    }

    pub fn write(&self, request: &SnippetRequest, values: &Map<String, Value>) -> Snippet {
        let chosen = Chosen::new(self.options, values);
        let mut request = request.clone();
        option::apply(self.options, &chosen, &mut request);
        let gaps = self
            .lacks
            .iter()
            .copied()
            .filter(|gap| request.needs(*gap))
            .collect();
        if self.types_forms {
            request.drop_plain_form_type();
        }
        if self.joins_headers {
            request.join_headers();
        }
        if self.id != shell::apivo::TARGET.id {
            request.add_session_token();
        }
        let mut code = Code::new(option::indent(self.options, &chosen));
        (self.write)(&request, &chosen, &mut code);
        Snippet {
            code: code.finish(),
            gaps,
        }
    }
}

/// Ordered by language name, the most used library of each language first. Terminal commands come first
/// since everyone can use them.
static TARGETS: &[&Target] = &[
    &shell::curl::TARGET,
    &shell::httpie::TARGET,
    &shell::wget::TARGET,
    &shell::apivo::TARGET,
    &c::TARGET,
    &csharp::http_client::TARGET,
    &csharp::rest_sharp::TARGET,
    &dart::http::TARGET,
    &dart::dio::TARGET,
    &go::TARGET,
    &http::TARGET,
    &java::ok_http::TARGET,
    &java::net_http::TARGET,
    &java::unirest::TARGET,
    &javascript::fetch::TARGET,
    &javascript::jquery::TARGET,
    &javascript::xhr::TARGET,
    &kotlin::TARGET,
    &node::axios::TARGET,
    &node::fetch::TARGET,
    &node::https::TARGET,
    &node::request::TARGET,
    &node::unirest::TARGET,
    &objective_c::TARGET,
    &ocaml::TARGET,
    &php::curl::TARGET,
    &php::guzzle::TARGET,
    &php::request2::TARGET,
    &php::pecl::TARGET,
    &powershell::TARGET,
    &python::requests::TARGET,
    &python::http_client::TARGET,
    &python::httpx::TARGET,
    &r::httr::TARGET,
    &r::rcurl::TARGET,
    &ruby::TARGET,
    &rust::TARGET,
    &swift::TARGET,
];

pub fn targets() -> &'static [&'static Target] {
    TARGETS
}

pub fn target(id: &str) -> Option<&'static Target> {
    let id = crate::current_id(id);
    targets().iter().find(|target| target.id == id).copied()
}
