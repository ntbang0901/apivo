use s1post_exchange::ENVIRONMENT_ID;
use s1post_store::{EnvironmentDoc, VariableDoc, id_from};

use super::{Builder, text::one_line, variables};
use crate::model::{Operation, Server};

const NOWHERE: &str = "http://localhost";

impl<'a> Builder<'_, 'a> {
    /// Set the `baseUrl` variable. With several servers, each one becomes an environment.
    pub(super) fn servers(&mut self) -> Vec<EnvironmentDoc> {
        let mut servers = self.api.servers.clone();
        if servers.is_empty() {
            servers.push(Server {
                url: "/".into(),
                ..Server::default()
            });
        }
        let first = &servers[0];
        let url = self.whole(&first.url);
        let is_nowhere = url.starts_with(NOWHERE) && !first.url.contains("://");
        // A spec with only webhooks has no request that uses this variable.
        if is_nowhere && !self.api.operations.is_empty() {
            self.notes.add(
                "",
                "The spec does not say where the server is. Change the baseUrl variable of the collection to the real \
                address before sending",
            );
        }
        let new = variables::plain("", first.description);
        self.variables.claim("server", "baseUrl", "", new);
        let mut environments: Vec<EnvironmentDoc> = vec![];
        for (index, server) in servers.iter().enumerate() {
            let (url, mut own) = self.address(server);
            if index == 0 {
                self.variables.set("baseUrl", &url);
            }
            if servers.len() == 1 {
                break;
            }
            let id = id_from(&format!("{} environment {}", self.id, server.url));
            if environments
                .iter()
                .any(|one| one.extra.get(ENVIRONMENT_ID).and_then(|id| id.as_str()) == Some(&id))
            {
                continue;
            }
            own.insert(0, VariableDoc::new("baseUrl", url.clone()));
            let mut environment = EnvironmentDoc {
                name: server_name(server, &url, &environments),
                description: server.description.to_owned(),
                variables: own,
                ..EnvironmentDoc::default()
            };
            environment.extra.insert(ENVIRONMENT_ID.into(), id.into());
            environments.push(environment);
        }
        environments
    }

    /// What goes in front of the path of a request.
    pub(super) fn base_of(&mut self, operation: &Operation<'a>) -> String {
        let Some(server) = operation.servers.first() else {
            return "{{baseUrl}}".into();
        };
        if self
            .api
            .servers
            .first()
            .is_some_and(|one| one.url == server.url)
        {
            return "{{baseUrl}}".into();
        }
        let (url, _) = self.address(server);
        let new = variables::plain(&url, server.description);
        let owner = format!("server {}", server.url);
        format!(
            "{{{{{}}}}}",
            self.variables.claim(&owner, "baseUrl", "", new)
        )
    }

    /// The full address with `{name}` turned into variables, and the values of those variables.
    fn address(&mut self, server: &Server<'a>) -> (String, Vec<VariableDoc>) {
        let whole = self.whole(&server.url);
        let mut url = String::new();
        let mut own = vec![];
        let mut rest = whole.as_str();
        while let Some((before, name, after)) = next_name(rest) {
            let known = server.variables.iter().find(|one| one.name == name);
            let value = known.map_or("", |one| match (one.value, one.choices.first()) {
                ("", Some(first)) => first,
                (value, _) => value,
            });
            let description = known.map_or(String::new(), |one| {
                super::param::with_choices(one.description, &one.choices)
            });
            if known.is_none() {
                let text = format!(
                    "The address {} uses {{{name}}} but the spec does not give its value. \
                    Fill in the variable {name}",
                    server.url
                );
                self.notes.add("", text);
            }
            let new = variables::plain(value, &description);
            let owner = format!("server variable {name}");
            let name = variables::clean_name(name);
            let name = self.variables.claim(&owner, &name, "Server", new);
            url += before;
            url += &format!("{{{{{name}}}}}");
            if own.iter().all(|one: &VariableDoc| one.name != name) {
                own.push(VariableDoc::new(name, value));
            }
            rest = after;
        }
        url += rest;
        (url.trim_end_matches('/').to_owned(), own)
    }

    /// Resolve a relative address against where the spec was downloaded from.
    fn whole(&self, address: &str) -> String {
        let address = address.trim();
        if let Some(whole) = with_host(address) {
            return whole;
        }
        let from = self.schemas.refs.files.address();
        let from = from.and_then(|from| url::Url::parse(from).ok());
        match from.and_then(|from| from.join(address).ok()) {
            // The library encodes `{name}` as `%7Bname%7D`.
            Some(url) => url.to_string().replace("%7B", "{").replace("%7D", "}"),
            None => format!("{NOWHERE}/{}", without_dots(address)),
        }
    }

    /// Relative addresses outside `servers`, such as the token URL, resolve against the API server rather than the
    /// spec location. Written with a variable when possible, so they follow the environment.
    pub(super) fn beside_server(&self, address: &str) -> String {
        let address = address.trim();
        if let Some(whole) = with_host(address) {
            return whole;
        }
        let base = self.variables.text("baseUrl");
        let host = base.find("://").map_or(0, |at| at + 3);
        let path = base[host..].find('/').map(|at| host + at);
        let rest = without_dots(address);
        match path.filter(|_| address.starts_with(['/', '.'])) {
            Some(path) if !address.starts_with("./") => format!("{}/{rest}", &base[..path]),
            _ => format!("{{{{baseUrl}}}}/{rest}"),
        }
    }
}

/// The full address, when it names a server.
fn with_host(address: &str) -> Option<String> {
    if let Some(rest) = address.strip_prefix("//") {
        return Some(format!("https://{rest}"));
    }
    if address.contains("://") || address.starts_with('{') {
        return Some(address.to_owned());
    }
    let head = address.split(['/', ':']).next().unwrap_or_default();
    if head == "localhost" {
        return Some(format!("http://{address}"));
    }
    // Leaving out `https://` is a common mistake.
    let is_host = head.contains('.') && !head.starts_with('.');
    is_host.then(|| format!("https://{address}"))
}

/// Strip leading `/`, `./` and `../` segments.
fn without_dots(path: &str) -> &str {
    let mut rest = path;
    while let Some(next) = ["/", "./", "../"]
        .iter()
        .find_map(|start| rest.strip_prefix(start))
    {
        rest = next;
    }
    rest
}

/// The part before, the name in braces, the part after.
pub(super) fn next_name(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_once('{')?;
    let (name, after) = rest.split_once('}')?;
    Some((before, name, after))
}

fn server_name(server: &Server, url: &str, known: &[EnvironmentDoc]) -> String {
    let line = server.description.lines().next().unwrap_or_default();
    let host = url.split_once("://").map_or(url, |(_, rest)| rest);
    let names = [server.name, line, host];
    let name = names.into_iter().find(|name| !name.trim().is_empty());
    let name = one_line(name.unwrap_or(url), 60);
    let numbered = (2..).map(|number| format!("{name} {number}"));
    std::iter::once(name.clone())
        .chain(numbered)
        .find(|name| known.iter().all(|one| one.name != *name))
        .unwrap_or_default()
}
