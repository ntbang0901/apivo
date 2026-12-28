use s1post_store::Field;

use super::{Builder, Target, param::spread, server::next_name, variables};
use crate::{
    files::Issue,
    model::{Operation, Param, Place, Style},
};

/// The address of a request, split into the parts `RequestDoc` uses.
#[derive(Default)]
pub(super) struct Address {
    pub url: String,
    pub path_params: Vec<Field>,
    /// What follows a `?` written inside the path itself.
    pub params: Vec<Field>,
}

impl<'a> Builder<'_, 'a> {
    pub(super) fn address_of(
        &mut self,
        operation: &Operation<'a>,
        id: &str,
        target: Target,
    ) -> Address {
        match target {
            Target::Api => self.path(operation, id),
            Target::Webhook => {
                let new = variables::plain("http://localhost", "");
                let name = self.variables.claim("webhook", "webhookUrl", "", new);
                Address {
                    url: format!("{{{{{name}}}}}"),
                    ..Address::default()
                }
            }
            Target::Callback => self.callback(operation.path),
        }
    }

    fn path(&mut self, operation: &Operation<'a>, id: &str) -> Address {
        let mut address = Address {
            url: self.base_of(operation),
            ..Address::default()
        };
        // What follows `#` only tells apart operations that share a path, it is not sent.
        let path = operation.path.split('#').next().unwrap_or_default();
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        for segment in path.strip_prefix('/').unwrap_or(path).split('/') {
            address.url.push('/');
            let is_simple = segment.starts_with('{')
                && segment.matches('{').count() == 1
                && segment
                    .split_once('}')
                    .is_some_and(|(_, after)| after.is_empty() || after.starts_with('.'));
            if !is_simple {
                address.url += &self.inline(segment, operation, id);
                continue;
            }
            let Some((_, name, after)) = next_name(segment) else {
                continue;
            };
            let shown = variables::clean_name(name);
            address.url += &format!(":{shown}{after}");
            if address.path_params.iter().all(|one| one.name != shown) {
                let (value, description) = self.path_value(name, operation, id);
                address.path_params.push(Field {
                    description,
                    ..Field::new(shown, value)
                });
            }
        }
        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            let pair = self.inline(pair, operation, id);
            let (name, value) = match pair.split_once('=') {
                Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
                None => (pair, None),
            };
            address.params.push(Field {
                name,
                value,
                ..Field::default()
            });
        }
        address
    }

    /// A `{name}` in the middle of a segment cannot be written as `:name`, so it becomes a variable.
    fn inline(&mut self, segment: &str, operation: &Operation<'a>, id: &str) -> String {
        let mut text = String::new();
        let mut rest = segment;
        while let Some((before, name, after)) = next_name(rest) {
            let (value, description) = self.path_value(name, operation, id);
            let new = variables::plain(&value, &description);
            let owner = format!("path {name}");
            let name = variables::clean_name(name);
            let name = self.variables.claim(&owner, &name, "Param", new);
            text += before;
            text += &format!("{{{{{name}}}}}");
            rest = after;
        }
        text + rest
    }

    fn path_value(&mut self, name: &str, operation: &Operation<'a>, id: &str) -> (String, String) {
        let name = name.trim_start_matches('+').trim_end_matches(['+', '*']);
        let of = |place| {
            let mut params = operation.params.iter();
            params.find(|param| param.name == name && param.place == place)
        };
        let Some(param) = of(Place::Path).or_else(|| of(Place::Query)) else {
            let text = format!("the address has {{{name}}} but the spec does not declare it");
            self.issue(id, &Issue::new(operation.at, text));
            return ("string".into(), String::new());
        };
        (self.path_text(param), self.describe(param))
    }

    fn path_text(&self, param: &Param<'a>) -> String {
        let value = self.param_value(param);
        let text = spread(param, &value);
        match param.style {
            Style::Label => format!(".{text}"),
            Style::Matrix => format!(";{text}"),
            _ => text,
        }
    }

    /// A callback address is an expression that takes data from the original request, for example
    /// `{$request.body#/url}/done`.
    fn callback(&mut self, expression: &str) -> Address {
        let mut address = Address::default();
        let whole = format!("{{{expression}}}");
        let expression = if expression.starts_with('$') {
            &whole
        } else {
            expression
        };
        let mut rest = expression;
        while let Some((before, name, after)) = next_name(rest) {
            let last = name.rsplit(['/', '.', '#']).next().unwrap_or(name);
            let name = variables::clean_name(last);
            let is_start = address.url.is_empty() && before.is_empty();
            let value = if is_start { "http://localhost" } else { "" };
            let owner = format!("callback {name}");
            let new = variables::plain(value, "");
            let name = self.variables.claim(&owner, &name, "Callback", new);
            address.url += before;
            address.url += &format!("{{{{{name}}}}}");
            rest = after;
        }
        address.url += rest;
        if let Some((url, query)) = address.url.clone().split_once('?') {
            address.url = url.to_owned();
            address.params = query
                .split('&')
                .filter(|pair| !pair.is_empty())
                .map(|pair| match pair.split_once('=') {
                    Some((name, value)) => Field::new(name, value),
                    None => Field {
                        name: pair.to_owned(),
                        ..Field::default()
                    },
                })
                .collect();
        }
        address
    }
}
