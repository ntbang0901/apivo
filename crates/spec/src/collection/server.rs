use s1post_exchange::ENVIRONMENT_ID;
use s1post_store::{EnvironmentDoc, VariableDoc, id_from};

use super::{Builder, text::one_line, variables};
use crate::model::{Operation, Server};

const NOWHERE: &str = "http://localhost";

impl<'a> Builder<'_, 'a> {
    /// Đặt biến `baseUrl`. Có nhiều máy chủ thì mỗi máy chủ thành một môi trường.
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
        if url.starts_with(NOWHERE) && !first.url.contains("://") {
            self.notes.add(
                "",
                "Đặc tả không ghi máy chủ nằm ở đâu. Sửa biến baseUrl của collection thành địa chỉ \
                 thật trước khi gửi",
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

    /// Phần đứng trước đường dẫn của một request.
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

    /// Địa chỉ đầy đủ với `{tên}` đổi thành biến, và giá trị của các biến đó.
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
                    "Địa chỉ {} dùng {{{name}}} nhưng đặc tả không nói giá trị của nó. \
                     Điền vào biến {name}",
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

    /// Ghép địa chỉ tương đối với nơi đã tải đặc tả về.
    pub(super) fn whole(&self, address: &str) -> String {
        let address = address.trim();
        let is_whole = address.contains("://") || address.starts_with('{');
        if is_whole || address.starts_with("//") {
            return match address.strip_prefix("//") {
                Some(rest) => format!("https://{rest}"),
                None => address.to_owned(),
            };
        }
        let head = address.split(['/', ':']).next().unwrap_or_default();
        if head == "localhost" {
            return format!("http://{address}");
        }
        // Quên ghi `https://` là lỗi hay gặp.
        if head.contains('.') && !head.starts_with('.') {
            return format!("https://{address}");
        }
        let from = self.schemas.refs.files.address();
        let from = from.and_then(|from| url::Url::parse(from).ok());
        match from.and_then(|from| from.join(address).ok()) {
            // Thư viện mã hóa `{tên}` thành `%7Btên%7D`.
            Some(url) => url.to_string().replace("%7B", "{").replace("%7D", "}"),
            None => format!("{NOWHERE}/{}", address.trim_start_matches(['/', '.'])),
        }
    }
}

/// Phần trước, tên trong ngoặc, phần sau.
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
